#![cfg(feature = "compiler")]

use plico_tree::{Size, TreeTester};
use plico_tyle::FrameScript;
use std::time::Duration;

#[test]
fn raf_commits_one_complete_batch_per_virtual_frame() {
    let source = r#"
        pub fn animate() -> void {
            let mut frame = 0;
            loop {
                column().padding(8.0).show() {
                    text("Frame ${frame}").show();
                    text("Time ${frame_time():.3}").show();
                };
                frame = frame + 1;
                raf();
            }
        }
    "#;
    let view = FrameScript::compile(source).unwrap();
    let mut tester = TreeTester::with_viewport(view, Size::new(300., 160.));
    assert!(tester.has_text("Frame 0"));
    assert!(tester.has_text("Time 0.000"));
    assert_eq!(tester.view().committed_frames(), 1);
    tester.frame();
    assert_eq!(tester.view().committed_frames(), 1);
    tester.advance(Duration::from_millis(20));
    assert!(tester.has_text("Frame 1"));
    assert!(tester.has_text("Time 0.020"));
    assert_eq!(tester.view().committed_frames(), 2);
    tester.advance(Duration::from_millis(20));
    assert!(tester.has_text("Frame 2"));
    assert!(tester.view().error().is_none());
}

#[test]
fn cooperative_yields_and_failed_frames_preserve_last_commit() {
    let source = r#"
        pub fn animate() -> void {
            text("First frame").show();
            raf();
            text("Second frame part A").show();
            yield;
            text("Second frame part B").show();
            raf();
            for i in 0..2 { text("Duplicate").show(); }
            raf();
        }
    "#;
    let mut tester =
        TreeTester::with_viewport(FrameScript::compile(source).unwrap(), Size::new(300., 160.));
    assert!(tester.has_text("First frame"));
    tester.advance(Duration::from_millis(16));
    assert!(tester.has_text("First frame"));
    assert!(!tester.has_text("Second frame part A"));
    tester.advance(Duration::from_millis(16));
    assert!(tester.has_text("Second frame part A"));
    assert!(tester.has_text("Second frame part B"));
    tester.advance(Duration::from_millis(16));
    assert!(tester.has_text("Second frame part A"));
    assert!(tester.view().error().is_some());
    assert!(!tester.view().is_running());
    assert_eq!(tester.view().committed_frames(), 2);
}

#[test]
fn interrupted_frame_keeps_one_clock_sample_and_never_exposes_partial_ui() {
    let source = r#"
        pub fn animate() -> void {
            text("Previous").show();
            raf();
            text("Start ${frame_time():.3}").show();
            let mut total = 0;
            for i in 0..20000 { total = total + i; }
            text("End ${frame_time():.3} ${total}").show();
            raf();
        }
    "#;
    let mut tester =
        TreeTester::with_viewport(FrameScript::compile(source).unwrap(), Size::new(300., 160.));
    tester.advance(Duration::from_millis(16));
    assert_eq!(tester.view().committed_frames(), 1);
    assert!(tester.has_text("Previous"));
    for _ in 0..20 {
        if tester.view().committed_frames() == 2 {
            break;
        }
        tester.advance(Duration::from_millis(16));
    }
    assert_eq!(tester.view().committed_frames(), 2);
    assert!(tester.has_text("Start 0.016"));
    assert!(tester.has_text("End 0.016 199990000"));
}
