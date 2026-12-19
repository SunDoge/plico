#![cfg(feature = "watch")]

use plico_tree::{TreeTester, prelude::*};
use plico_tyle::{LiveScript, NativeComponents};
use std::{
    fs,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

#[derive(Clone, tyle::Tyle)]
struct Counter {
    count: i64,
}

#[derive(tyle::Tyle)]
struct Reset {
    label: String,
    enabled: bool,
}

#[test]
fn file_save_wakes_host_and_failed_edits_leave_native_actions_live() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("counter.tyl");
    let source = include_str!("../examples/hybrid.tyl");
    fs::write(&path, source).unwrap();
    let mut components = NativeComponents::default();
    components
        .register("reset", |ui, props: &Reset| {
            button(&props.label)
                .disabled(!props.enabled)
                .show(ui)
                .clicked()
                .then(|| "reset".into())
        })
        .unwrap();
    let view = LiveScript::open(&path, Counter { count: 0 }, components).unwrap();
    let mut tester = TreeTester::new(view);
    tester.click("Add");
    assert!(tester.has_text("Count: 1"));

    let (tx, rx) = mpsc::channel();
    tester.view_mut().set_wake_callback(Arc::new(move || {
        let _ = tx.send(());
    }));
    let save = |tester: &mut TreeTester<LiveScript<Counter>>, edit: &str| {
        let temp = dir.path().join("edit.tmp");
        fs::write(&temp, edit).unwrap();
        fs::rename(temp, &path).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap();
            if tester.view_mut().poll_updates() {
                break;
            }
        }
        tester.source.update(|_| {});
        tester.frame();
    };
    save(&mut tester, "broken");
    assert!(tester.view().reload_error().is_some());
    tester.click("Add");
    assert!(tester.has_text("Count: 2"));
    save(&mut tester, &source.replace("Count:", "Reloaded:"));
    assert!(tester.view().reload_error().is_none());
    assert!(tester.has_text("Reloaded: 2"));
    tester.click("Reset");
    assert!(tester.has_text("Reloaded: 0"));
}
