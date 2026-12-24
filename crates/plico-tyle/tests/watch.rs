#![cfg(feature = "watch")]

use plico_tree::{TreeTester, TreeView};
use plico_tyle::LiveScript;
use std::{
    fs,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

#[path = "../examples/hybrid/fixture.rs"]
mod fixture;
use fixture::Counter;

#[test]
fn file_save_wakes_host_and_failed_edits_leave_native_actions_live() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("counter.tyl");
    let source = include_str!("../examples/hybrid.tyl");
    fs::write(&path, source).unwrap();
    let components = fixture::components().unwrap();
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

#[cfg(feature = "packages")]
#[test]
fn package_edits_preserve_state_and_keep_the_last_valid_view_and_reducer() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("tyle.toml"),
        "[package]\nname = \"example.org/radix\"\n",
    )
    .unwrap();
    fs::create_dir(root.join("page")).unwrap();
    fs::create_dir_all(root.join("components/label")).unwrap();
    let entry = root.join("page/main.tyl");
    let label = root.join("components/label/title.tyl");
    let source = r#"
import "local/components/label";
pub fn view(state: Counter) -> void {
    column().show() {
        text(label::title()).show();
        button("Add", "add").show();
    }
}
pub fn update(state: Counter, action: str) -> Counter {
    return Counter { count: state.count + 1 };
}
"#;
    fs::write(&entry, source).unwrap();
    fs::write(&label, r#"pub fn title() -> str { return "First"; }"#).unwrap();
    let live = LiveScript::open_package(
        root,
        "page",
        &["components"],
        Counter { count: 0 },
        Default::default(),
    )
    .unwrap();
    let mut tester = TreeTester::new(live);
    let (tx, rx) = mpsc::channel();
    tester.view_mut().set_wake_callback(Arc::new(move || {
        let _ = tx.send(());
    }));
    let mut save = |file: &std::path::Path, text: &str, expected: &str, invalid: bool| {
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, text).unwrap();
        fs::rename(tmp, file).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap();
            if !tester.view_mut().poll_updates() {
                continue;
            }
            tester.source.update(|_| {});
            tester.frame();
            if tester.has_text(expected) && tester.view().reload_error().is_some() == invalid {
                break;
            }
        }
        tester.click("Add");
        tester.view().script.state().count
    };
    assert_eq!(save(&label, "broken", "First", true), 1);
    assert_eq!(
        save(
            &label,
            r#"pub fn title() -> str { return "Second"; }"#,
            "Second",
            false
        ),
        2
    );
    let invalid = source
        .replace("fn update(", "fn other(")
        .replace("label::title()", "\"Rejected\"");
    assert_eq!(save(&entry, &invalid, "Second", true), 3);
    let edited = source
        .replace("label::title()", "\"Third\"")
        .replace("+ 1", "+ 2");
    assert_eq!(save(&entry, &edited, "Third", false), 5);
    // New setters in a dependency must change the generated API, including
    // when the previous reload kept the same names and only changed text.
    let styled = source.replace("text(label::title())", "label::caption()");
    let component = r#"
import "plico" as ui;
pub fn title() -> str { return "Fourth"; }
pub fn caption() -> ui::TextBuilder { return ui::text(title()).weight(600); }
"#;
    assert_eq!(save(&label, component, "Third", false), 7);
    assert_eq!(save(&entry, &styled, "Fourth", false), 8);
    assert!(tester.view().syntax_cache_hits().unwrap() > 0);
}
