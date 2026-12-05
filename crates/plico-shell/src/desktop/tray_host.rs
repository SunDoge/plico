//! Observe StatusNotifier host availability without waking an idle application to poll D-Bus.
//! The idle-wakeup policy follows MyGO 79450a1dc1165417957c0b4a21cc708f231cddc1.

use futures_util::{
    StreamExt, TryStreamExt,
    future::{AbortHandle, Abortable, ready},
    stream::select_all,
};
use zbus::{
    Connection, MatchRule, Message, MessageStream, Proxy, message::Type, proxy::CacheProperties,
    zvariant::Value,
};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const PATH: &str = "/StatusNotifierWatcher";
const DBUS: &str = "org.freedesktop.DBus";
const HOST_PROPERTY: &str = "IsStatusNotifierHostRegistered";

pub(super) struct Monitor(AbortHandle);

impl Monitor {
    pub(super) fn start(emit: impl Fn(bool) + Send + 'static) -> std::io::Result<Self> {
        let (abort, registration) = AbortHandle::new_pair();
        std::thread::Builder::new()
            .name("plico-tray-host".into())
            .spawn(move || {
                let outcome = futures_lite::future::block_on(Abortable::new(
                    async {
                        let connection = Connection::session().await?;
                        observe(&connection, &emit).await
                    },
                    registration,
                ));
                if let Ok(outcome) = outcome {
                    emit(false);
                    if let Err(error) = outcome {
                        tracing::debug!(%error, "Tray host observation stopped");
                    }
                }
            })?;
        Ok(Self(abort))
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn observe(connection: &Connection, emit: &impl Fn(bool)) -> zbus::Result<()> {
    // A match rule can be installed before the watcher has an owner. This
    // covers both startup with no panel and replacement of a running panel.
    let rules = [
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(DBUS)?
            .interface(DBUS)?
            .member("NameOwnerChanged")?
            .arg(0, WATCHER)?
            .build(),
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(WATCHER)?
            .path(PATH)?
            .interface(WATCHER)?
            .member("StatusNotifierHostRegistered")?
            .build(),
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(WATCHER)?
            .path(PATH)?
            .interface(WATCHER)?
            .member("StatusNotifierHostUnregistered")?
            .build(),
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(WATCHER)?
            .path(PATH)?
            .interface("org.freedesktop.DBus.Properties")?
            .member("PropertiesChanged")?
            .arg(0, WATCHER)?
            .build(),
    ];
    let mut streams = Vec::with_capacity(rules.len());
    for rule in rules {
        streams.push(MessageStream::for_match_rule(rule, connection, Some(16)).await?);
    }
    let mut changes = select_all(streams).try_filter(|signal| ready(host_changed(signal)));
    let watcher: Proxy<'_> = zbus::proxy::Builder::new(connection)
        .destination(WATCHER)?
        .path(PATH)?
        .interface(WATCHER)?
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let mut previous = None;
    loop {
        let available = watcher
            .get_property::<bool>(HOST_PROPERTY)
            .await
            .unwrap_or(false);
        if previous != Some(available) {
            emit(available);
            previous = Some(available);
        }
        let Some(signal) = changes.next().await else {
            return Ok(());
        };
        signal?;
    }
}

fn host_changed(signal: &Message) -> bool {
    if signal
        .header()
        .member()
        .is_none_or(|name| name != "PropertiesChanged")
    {
        return true;
    }
    type Change<'a> = (
        String,
        std::collections::HashMap<String, Value<'a>>,
        Vec<String>,
    );
    signal
        .body()
        .deserialize::<Change<'_>>()
        .is_ok_and(|(_, changed, invalidated)| {
            changed.contains_key(HOST_PROPERTY)
                || invalidated.iter().any(|name| name == HOST_PROPERTY)
        })
}

#[cfg(test)]
mod tests;
