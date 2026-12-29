use super::{Command, Group, Proxy, Sender, channel, identity, kde};
use ashpd::WindowIdentifier;
use ashpd::desktop::Session;
use ashpd::desktop::global_shortcuts::{Activated, Deactivated, NewShortcut, ShortcutsChanged};
use futures_util::StreamExt;
use std::time::Duration;
use tokio::time::timeout;

pub(super) async fn run(
    group: &mut Group,
    commands: &mut channel::UnboundedReceiver<Command>,
    sender: &Sender,
    app_id: Option<&str>,
) -> Result<Option<Command>, String> {
    let (proxy, session, component) = timeout(Duration::from_secs(10), async {
        let (proxy, component) = identity::connect(app_id).await.map_err(|e| e.to_string())?;
        let session = proxy
            .create_session(Default::default())
            .await
            .map_err(|e| e.to_string())?;
        Ok::<_, String>((proxy, session, component))
    })
    .await
    .map_err(|_| "timed out opening the global shortcuts portal")??;

    // Each session allows one BindShortcuts. Collect changes queued while
    // connecting so adjacent register() calls share one authorization dialog.
    group.drain(commands);
    let result = if group.actions.is_empty() {
        Ok(None)
    } else {
        tokio::select! {
            biased;
            command = commands.recv() => Ok(command),
            result = listen(group, sender, &proxy, &session, component) => result.map(|()| None),
        }
    };
    let _ = timeout(Duration::from_secs(1), session.close()).await;
    for action in &mut group.actions {
        action.set_pressed(sender, false, None);
    }
    result
}

async fn listen(
    group: &mut Group,
    sender: &Sender,
    proxy: &Proxy,
    session: &Session<Proxy>,
    component: Option<kde::Component>,
) -> Result<(), String> {
    // A press and release can both be queued before we poll. Keep them
    // on one stream so a release cannot overtake the preceding press.
    let mut signals = proxy
        .receive_all_signals()
        .await
        .map_err(|e| e.to_string())?;
    let mut closed = session.receive_closed().await.map_err(|e| e.to_string())?;
    tokio::select! {
        _ = closed.next() => return Err("desktop closed the shortcut session".into()),
        result = bind(group, sender, proxy, session, component) => result?,
    }
    if group.actions.is_empty() {
        return Ok(());
    }

    let session_path = serde_json::to_value(session).map_err(|e| e.to_string())?;
    loop {
        let signal = tokio::select! {
            signal = signals.next() => signal.ok_or("portal shortcut stream ended")?,
            _ = closed.next() => return Err("desktop closed the shortcut session".into()),
        };
        let body = signal.body();
        match signal.header().member().map(|member| member.as_str()) {
            Some("Activated") => {
                let event = body.deserialize::<Activated>().map_err(|e| e.to_string())?;
                if session_path.as_str() == Some(event.session_handle().as_str())
                    && let Some(action) = group.action_mut(event.shortcut_id())
                {
                    let token = event
                        .options()
                        .get("activation_token")
                        .and_then(|v| v.downcast_ref::<&str>().ok())
                        .map(str::to_owned);
                    action.set_pressed(sender, true, token);
                }
            }
            Some("Deactivated") => {
                let event = body
                    .deserialize::<Deactivated>()
                    .map_err(|e| e.to_string())?;
                if session_path.as_str() == Some(event.session_handle().as_str())
                    && let Some(action) = group.action_mut(event.shortcut_id())
                {
                    action.set_pressed(sender, false, None);
                }
            }
            Some("ShortcutsChanged") => {
                let event = body
                    .deserialize::<ShortcutsChanged>()
                    .map_err(|e| e.to_string())?;
                if session_path.as_str() == Some(event.session_handle().as_str()) {
                    group.changed(sender, event.shortcuts());
                }
            }
            _ => {}
        }
    }
}

async fn bind(
    group: &mut Group,
    sender: &Sender,
    proxy: &Proxy,
    session: &Session<Proxy>,
    component: Option<kde::Component>,
) -> Result<(), String> {
    // Already configured shortcuts are active on session creation. Reuse
    // the user's actual triggers without reopening the configuration UI.
    let saved = timeout(
        Duration::from_secs(10),
        proxy.list_shortcuts(session, Default::default()),
    )
    .await
    .map_err(|_| "timed out listing global shortcuts")?
    .ok()
    .and_then(|response| response.response().ok());
    let bound;
    let shortcuts = if let Some(saved) = saved
        .as_ref()
        .filter(|saved| group.matches(saved.shortcuts()))
    {
        saved.shortcuts()
    } else {
        let shortcuts: Vec<_> = group
            .actions
            .iter()
            .map(|action| {
                NewShortcut::new(&action.id, &action.description)
                    .preferred_trigger(Some(action.trigger.as_str()))
            })
            .collect();
        let parent = if let Some(parent) = group.parent.take() {
            timeout(Duration::from_secs(2), parent)
                .await
                .ok()
                .flatten()
                .map(WindowIdentifier::from_xdg_foreign_exported)
        } else {
            None
        };
        let response = proxy
            .bind_shortcuts(session, &shortcuts, parent.as_ref(), Default::default())
            .await
            .map_err(|e| e.to_string())?;
        bound = response.response().map_err(|e| e.to_string())?;
        bound.shortcuts()
    };
    let unassigned = match component {
        Some(component) => component.verify(proxy.connection(), group, shortcuts).await,
        None => Vec::new(),
    };
    group.bound(sender, shortcuts, &unassigned);
    Ok(())
}
