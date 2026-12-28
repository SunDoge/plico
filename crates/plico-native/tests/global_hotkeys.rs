#![cfg(all(feature = "global-hotkeys", target_os = "linux"))]
use plico_native::hotkeys::{GlobalShortcuts, HotkeyEvent};
use std::{
    process::Command,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

fn child(test: &str, flag: &str) -> Command {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--ignored", "--exact", test]).env(flag, "1");
    cmd
}

#[test]
#[ignore = "requires an isolated X11 display and xdotool; run under xvfb-run"]
fn native_registration_delivery_conflict_and_release() {
    const CHILD: &str = "PLICO_HOTKEY_TEST_CONFLICT_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let mut keys = GlobalShortcuts::<()>::new(Arc::new(|| {})).unwrap();
        let error = keys
            .register("foreign", "Ctrl+Shift+K", "Conflict", ())
            .unwrap_err();
        assert!(error.to_string().contains("already registered"), "{error}");
        return;
    }

    let (tx, rx) = mpsc::channel();
    let mut keys = GlobalShortcuts::new(Arc::new(move || {
        let _ = tx.send(());
    }))
    .unwrap();
    keys.register("toggle", "Ctrl+Shift+K", "Toggle test window", 17)
        .unwrap();
    std::assert_matches!(keys.try_next(), Some(HotkeyEvent::Registered { .. }));
    while rx.try_recv().is_ok() {}
    let mut second = GlobalShortcuts::<u32>::new(Arc::new(|| {})).unwrap();
    assert!(
        second
            .register("duplicate", "Ctrl+Shift+K", "Conflict", 0)
            .is_err()
    );
    assert!(
        child("native_registration_delivery_conflict_and_release", CHILD)
            .status()
            .unwrap()
            .success()
    );
    // Root has focus, not any application window. This exercises the OS grab.
    assert!(
        Command::new("xdotool")
            .args(["key", "ctrl+shift+k"])
            .status()
            .unwrap()
            .success()
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut pressed = false;
    let mut released = false;
    while !released {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap();
        while let Some(event) = keys.try_next() {
            match event {
                HotkeyEvent::Pressed { id, .. } => {
                    assert!(!pressed);
                    assert_eq!(keys.action(&id), Some(&17));
                    pressed = true;
                }
                HotkeyEvent::Released { id } => {
                    assert!(pressed);
                    assert_eq!(keys.action(&id), Some(&17));
                    released = true;
                }
                _ => {}
            }
        }
    }
    keys.unregister("toggle").unwrap();
    assert!(!keys.is_registered("toggle"));
    second
        .register("released", "Ctrl+Shift+K", "Released", 18)
        .unwrap();
    second.unregister_all().unwrap();
    // Drop must release native grabs too.
    keys.register("drop", "Ctrl+Shift+K", "Drop", 19).unwrap();
    drop(keys);
    second
        .register("after-drop", "Ctrl+Shift+K", "After drop", 20)
        .unwrap();
}

#[test]
#[ignore = "launches an isolated child without an X11 display"]
fn missing_display_is_an_error_instead_of_success() {
    const CHILD: &str = "PLICO_HOTKEY_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        assert!(GlobalShortcuts::<()>::new(Arc::new(|| {})).is_err());
        return;
    }
    assert!(
        child("missing_display_is_an_error_instead_of_success", CHILD)
            .env("XDG_SESSION_TYPE", "x11")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .status()
            .unwrap()
            .success()
    );
}
