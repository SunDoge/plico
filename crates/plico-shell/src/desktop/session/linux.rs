use super::{Emit, SessionEvent};
use futures_util::{
    StreamExt,
    future::{AbortHandle, Abortable, join},
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use zbus::{Connection, MatchRule, MessageStream, message::Type};

const SCREENSAVER_SERVICES: [&str; 2] = ["org.freedesktop.ScreenSaver", "org.gnome.ScreenSaver"];

mod wayland;
const MAX_AGE: Duration = Duration::from_secs(4);

#[derive(Default)]
pub(in crate::desktop) struct Status {
    sleep: AtomicBool,
    locks: [AtomicBool; 2],
    want_idle: AtomicBool,
    wake: futures_util::task::AtomicWaker,
    wayland: std::sync::OnceLock<Option<wayland::Idle>>,
    sample: Mutex<Option<(Instant, Duration)>>,
}

impl Status {
    pub(in crate::desktop) fn monitored(&self) -> bool {
        self.sleep.load(Ordering::Acquire)
            && self.locks.iter().any(|flag| flag.load(Ordering::Acquire))
    }

    pub(in crate::desktop) fn idle(&self) -> Option<Duration> {
        if let Some(observer) = self.wayland.get_or_init(wayland::Idle::start)
            && let Some(duration) = observer.duration()
        {
            return Some(duration);
        }
        self.want_idle.store(true, Ordering::Release);
        self.wake.wake();
        let (at, idle) = (*self.sample.lock().ok()?)?;
        (at.elapsed() < MAX_AGE).then_some(idle)
    }
}

// Never treat an unavailable service as zero idle time. Wayland compositors
// need not implement either of these interfaces.
async fn idle_time(bus: &Connection) -> Option<Duration> {
    let mutter = "org.gnome.Mutter.IdleMonitor";
    if let Ok(reply) = bus
        .call_method(
            Some(mutter),
            "/org/gnome/Mutter/IdleMonitor/Core",
            Some(mutter),
            "GetIdletime",
            &(),
        )
        .await
        && let Ok(ms) = reply.body().deserialize::<u64>()
    {
        return Some(Duration::from_millis(ms));
    }
    let service = SCREENSAVER_SERVICES[0];
    let reply = bus
        .call_method(
            Some(service),
            "/org/freedesktop/ScreenSaver",
            Some(service),
            "GetSessionIdleTime",
            &(),
        )
        .await
        .ok()?;
    Some(Duration::from_secs(
        reply.body().deserialize::<u32>().ok()?.into(),
    ))
}

async fn sample(bus: &Connection, status: &Status) {
    loop {
        std::future::poll_fn(|cx| {
            status.wake.register(cx.waker());
            if status.want_idle.swap(false, Ordering::AcqRel) {
                std::task::Poll::Ready(())
            } else {
                std::task::Poll::Pending
            }
        })
        .await;
        let at = Instant::now();
        let idle = idle_time(bus).await;
        if let Ok(mut sample) = status.sample.lock() {
            *sample = idle.map(|value| (at, value));
        }
        async_io::Timer::after(Duration::from_millis(500)).await;
    }
}

// A successful match rule alone says nothing about whether a desktop
// actually provides the service. Track owners without periodic bus traffic.
async fn watch_owner(bus: &Connection, service: &str, ready: &AtomicBool) -> zbus::Result<()> {
    // If only the owner query fails, keep delivering native signals.
    let _ = observe_owner(bus, service, ready).await;
    ready.store(false, Ordering::Release);
    std::future::pending().await
}

async fn observe_owner(bus: &Connection, service: &str, ready: &AtomicBool) -> zbus::Result<()> {
    let proxy = zbus::fdo::DBusProxy::new(bus).await?;
    let mut changes = proxy
        .receive_name_owner_changed_with_args(&[(0, service)])
        .await?;
    loop {
        ready.store(
            proxy.name_has_owner(service.try_into()?).await?,
            Ordering::Release,
        );
        if changes.next().await.is_none() {
            return Ok(());
        }
    }
}

pub(in crate::desktop) struct Monitor(AbortHandle);

impl Monitor {
    pub(in crate::desktop) fn start(status: Arc<Status>, emit: Emit) -> Result<Self, String> {
        let (abort, registration) = AbortHandle::new_pair();
        std::thread::Builder::new()
            .name("plico-session-events".into())
            .spawn(move || {
                let _ = futures_lite::future::block_on(Abortable::new(
                    join(observe_lock(&emit, &status), observe_sleep(&emit, &status)),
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

async fn observe_lock(emit: &Emit, status: &Status) {
    match Connection::session().await {
        Ok(connection) => {
            futures_util::future::join3(
                observe_screen_saver(&connection, SCREENSAVER_SERVICES[0], emit, &status.locks[0]),
                observe_screen_saver(&connection, SCREENSAVER_SERVICES[1], emit, &status.locks[1]),
                sample(&connection, status),
            )
            .await;
        }
        Err(error) => tracing::debug!(%error, "Screen saver observation unavailable"),
    }
}

async fn observe_screen_saver(
    connection: &Connection,
    service: &str,
    emit: &Emit,
    ready: &AtomicBool,
) {
    let result = async {
        let stream = screen_saver_signals(connection, service).await?;
        let result = futures_lite::future::race(
            watch_owner(connection, service, ready),
            observe(stream, SessionEvent::ScreenLocked, emit),
        )
        .await;
        ready.store(false, Ordering::Release);
        result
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

async fn observe_sleep(emit: &Emit, status: &Status) {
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
        let result = futures_lite::future::race(
            watch_owner(&connection, "org.freedesktop.login1", &status.sleep),
            observe(stream, SessionEvent::Suspending, emit),
        )
        .await;
        status.sleep.store(false, Ordering::Release);
        result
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
    fn session_status_requires_live_observers_and_fresh_samples() {
        let status = Status::default();
        assert!(!status.monitored());
        status.wayland.set(None).ok().unwrap();
        assert_eq!(status.idle(), None);
        status.sleep.store(true, Ordering::Release);
        assert!(!status.monitored());
        status.locks[0].store(true, Ordering::Release);
        assert!(status.monitored());
        *status.sample.lock().unwrap() = Some((Instant::now(), Duration::ZERO));
        assert_eq!(status.idle(), Some(Duration::ZERO));
        let stale = Instant::now() - MAX_AGE;
        status.locks[0].store(false, Ordering::Release);
        *status.sample.lock().unwrap() = Some((stale, Duration::ZERO));
        assert!(!status.monitored());
        assert_eq!(status.idle(), None);
    }

    #[test]
    #[ignore = "requires a running desktop with logind and a screensaver service"]
    fn live_session_reports_monitoring() {
        let status = Arc::new(Status::default());
        let _monitor = Monitor::start(status.clone(), Arc::new(|_| {})).unwrap();
        for _ in 0..50 {
            if status.monitored() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("no active session observer");
    }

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
