use super::{Emit, SessionEvent};
use futures_util::{
    StreamExt,
    future::{AbortHandle, Abortable, join},
};
use zbus::{Connection, MatchRule, MessageStream, message::Type};

const SCREENSAVER_SERVICES: [&str; 2] = ["org.freedesktop.ScreenSaver", "org.gnome.ScreenSaver"];

pub(in crate::desktop) struct Monitor(AbortHandle);

impl Monitor {
    pub(in crate::desktop) fn start(emit: Emit) -> Result<Self, String> {
        let (abort, registration) = AbortHandle::new_pair();
        std::thread::Builder::new()
            .name("plico-session-events".into())
            .spawn(move || {
                let _ = futures_lite::future::block_on(Abortable::new(
                    join(observe_lock(&emit), observe_sleep(&emit)),
                    registration,
                ));
            })
            .map_err(|error| error.to_string())?;
        Ok(Self(abort))
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn observe_lock(emit: &Emit) {
    match Connection::session().await {
        Ok(connection) => {
            join(
                observe_screen_saver(&connection, SCREENSAVER_SERVICES[0], emit),
                observe_screen_saver(&connection, SCREENSAVER_SERVICES[1], emit),
            )
            .await;
        }
        Err(error) => tracing::debug!(%error, "Screen saver observation unavailable"),
    }
}

async fn observe_screen_saver(connection: &Connection, service: &str, emit: &Emit) {
    let result = async {
        let stream = screen_saver_signals(connection, service).await?;
        observe(stream, SessionEvent::ScreenLocked, emit).await
    }
    .await;
    if let Err(error) = result {
        tracing::debug!(%error, %service, "Screen saver observation stopped");
    }
}

async fn screen_saver_signals(
    connection: &Connection,
    service: &str,
) -> zbus::Result<MessageStream> {
    // The freedesktop API appears at both /ScreenSaver and
    // /org/freedesktop/ScreenSaver. Match the owning service and interface.
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(service)?
        .interface(service)?
        .member("ActiveChanged")?
        .build();
    MessageStream::for_match_rule(rule, connection, Some(8)).await
}

async fn observe_sleep(emit: &Emit) {
    let result = async {
        let connection = Connection::system().await?;
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender("org.freedesktop.login1")?
            .path("/org/freedesktop/login1")?
            .interface("org.freedesktop.login1.Manager")?
            .member("PrepareForSleep")?
            .build();
        let stream = MessageStream::for_match_rule(rule, &connection, Some(8)).await?;
        observe(stream, SessionEvent::Suspending, emit).await
    }
    .await;
    if let Err(error) = result {
        tracing::debug!(%error, "System suspend observation stopped");
    }
}

async fn observe(mut signals: MessageStream, event: SessionEvent, emit: &Emit) -> zbus::Result<()> {
    while let Some(signal) = signals.next().await {
        if matches!(signal?.body().deserialize::<bool>(), Ok(true)) {
            emit(event);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{Arc, mpsc},
        time::Duration,
    };

    #[test]
    #[ignore = "requires an isolated D-Bus session; run with dbus-run-session"]
    fn screen_saver_activation_emits_lock_without_a_native_window() {
        for service in SCREENSAVER_SERVICES {
            let server = zbus::blocking::connection::Builder::session()
                .unwrap()
                .name(service)
                .unwrap()
                .build()
                .unwrap();
            // Like the monitor, create the client outside Tokio. A blocking
            // connection's stream needs its Tokio runtime even on drop.
            let client = futures_lite::future::block_on(Connection::session()).unwrap();
            let stream =
                futures_lite::future::block_on(screen_saver_signals(&client, service)).unwrap();
            let (tx, rx) = mpsc::channel();
            let emit: Emit = Arc::new(move |event| {
                let _ = tx.send(event);
            });
            let (abort, registration) = AbortHandle::new_pair();
            let observer = std::thread::spawn(move || {
                futures_lite::future::block_on(Abortable::new(
                    observe(stream, SessionEvent::ScreenLocked, &emit),
                    registration,
                ))
            });
            for active in [false, true] {
                server
                    .emit_signal(
                        None::<&str>,
                        "/ScreenSaver",
                        service,
                        "ActiveChanged",
                        &(active,),
                    )
                    .unwrap();
            }
            let received = rx.recv_timeout(Duration::from_secs(5));
            abort.abort();
            assert!(observer.join().unwrap().is_err());
            assert_eq!(received.unwrap(), SessionEvent::ScreenLocked);
            assert!(rx.try_recv().is_err());
        }
    }
}
