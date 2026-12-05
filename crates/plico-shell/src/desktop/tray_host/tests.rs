use super::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

struct Watcher(Arc<AtomicBool>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[test]
#[ignore = "requires an isolated D-Bus session; run with dbus-run-session"]
fn observes_late_host_registration_disappearance_and_watcher_replacement() {
    let (tx, rx) = mpsc::channel();
    let _monitor = Monitor::start(move |status| {
        let _ = tx.send(status);
    })
    .unwrap();
    let receive = || rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(!receive());

    let registered = Arc::new(AtomicBool::new(true));
    let server = zbus::blocking::connection::Builder::session()
        .unwrap()
        .name(WATCHER)
        .unwrap()
        .serve_at(PATH, Watcher(registered.clone()))
        .unwrap()
        .build()
        .unwrap();
    assert!(receive());

    registered.store(false, Ordering::Relaxed);
    server
        .emit_signal(
            None::<&str>,
            PATH,
            WATCHER,
            "StatusNotifierHostUnregistered",
            &(),
        )
        .unwrap();
    assert!(!receive());

    registered.store(true, Ordering::Relaxed);
    server
        .emit_signal(
            None::<&str>,
            PATH,
            WATCHER,
            "StatusNotifierHostRegistered",
            &(),
        )
        .unwrap();
    assert!(receive());
    server.release_name(WATCHER).unwrap();
    assert!(!receive());
    server.request_name(WATCHER).unwrap();
    assert!(receive());
}
