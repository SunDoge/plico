#![cfg(feature = "compiler")]

use plico_tree::TreeTester;
use plico_tyle::ScriptView;

#[derive(Clone, tyle::Tyle)]
struct Counter {
    count: i64,
}

#[test]
fn script_renders_and_handles_real_clicks() {
    let view = ScriptView::compile(
        include_str!("../examples/counter.tyl"),
        Counter { count: 0 },
    )
    .unwrap();
    let mut tester = TreeTester::with_viewport(view, (360., 180.));
    assert!(tester.has_text("Count: 0"));
    tester.click("Add");
    assert_eq!(tester.view().state().count, 1);
    assert!(tester.has_text("Count: 1"));
    tester.click("Subtract");
    assert_eq!(tester.view().state().count, 0);
    assert!(tester.has_text("Count: 0"));
    assert!(tester.view().error().is_none());
}

#[test]
fn invalid_declarations_do_not_replace_the_live_view() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            if state.count == 1 {
                for i in 0..2 { button("Duplicate", "try").show(); }
            }
            button("Try", "try").show();
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: state.count + 1 };
        }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let mut tester = TreeTester::with_viewport(view, (360., 180.));
    tester.click("Try");
    assert_eq!(tester.view().state().count, 0);
    assert!(tester.view().error().is_some());
    assert!(tester.has_text("Try"));
}

#[test]
fn call_sites_stay_stable_across_conditional_declarations_and_helper_reuse() {
    let source = r#"
        fn item(label: str) -> void { button(label, "toggle").show(); }
        pub fn view(state: Counter) -> void {
            column().gap(8.0).show() {
                if state.count == 1 { item("Conditional"); }
                item("First");
                item("Second");
                button("Toggle condition", "toggle").show();
            };
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: 1 - state.count };
        }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let mut tester = TreeTester::with_viewport(view, (360., 320.));
    let first = tester.expect("First").id;
    let second = tester.expect("Second").id;
    assert_ne!(first, second);
    tester.click("Toggle condition");
    assert!(tester.has_text("Conditional"));
    assert_eq!(tester.expect("First").id, first);
    assert_eq!(tester.expect("Second").id, second);
    tester.click("Toggle condition");
    assert!(!tester.has_text("Conditional"));
    assert_eq!(tester.expect("First").id, first);
    assert_eq!(tester.expect("Second").id, second);
}

#[test]
fn keyed_list_retains_identity_when_reordered() {
    let source = r#"
        fn order(state: Counter) -> Vec<i64> {
            if state.count == 0 { return Vec<i64>(1, 2, 3); }
            return Vec<i64>(3, 2, 1);
        }
        pub fn view(state: Counter) -> void {
            column().show() {
                for item in order(state).iter() {
                    keyed("${item}") { button("Item ${item}", "reverse").show(); };
                }
                button("Reverse", "reverse").show();
            };
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: 1 - state.count };
        }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let mut tester = TreeTester::with_viewport(view, (360., 320.));
    let first = tester.expect("Item 1").id;
    let third = tester.expect("Item 3").id;
    tester.click("Reverse");
    assert_eq!(tester.expect("Item 1").id, first);
    assert_eq!(tester.expect("Item 3").id, third);
    assert!(tester.view().error().is_none());
}

#[test]
fn controlled_toggles_and_scroll_use_existing_widgets() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            scroll().height_full().padding(8.0).show() {
                column().gap(8.0).background(UiColor::Panel).show() {
                    checkbox("Enabled", state.count == 1, "toggle").show();
                    switch("Active", state.count == 1, "toggle").show();
                    divider().show();
                    text("Count: ${state.count}").weight(600).color(UiColor::Muted).show();
                    spacer().show();
                };
            };
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: 1 - state.count };
        }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let mut tester = TreeTester::with_viewport(view, (360., 320.));
    tester.click_toggle("Enabled");
    assert_eq!(tester.view().state().count, 1);
    tester.click_toggle("Active");
    assert_eq!(tester.view().state().count, 0);
    assert!(tester.view().error().is_none());
}

#[test]
fn builder_methods_are_checked_before_execution() {
    let source = r#"
        pub fn view(state: Counter) -> void { text("Text").gap(8.0).show(); }
        pub fn update(state: Counter, action: str) -> Counter { return state; }
    "#;
    assert!(matches!(
        ScriptView::compile(source, Counter { count: 0 }),
        Err(plico_tyle::ScriptError::Compile { .. })
    ));
}

#[test]
fn script_can_build_a_large_keyed_declaration_with_bounded_vm_storage() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            column().show() {
                for item in 0..1000 {
                    keyed("${item}") { text("Item ${item}: ${state.count}").show(); };
                }
            };
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: state.count + 1 };
        }
    "#;
    let mut view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    view.dispatch("update".into()).unwrap();
    assert_eq!(view.state().count, 1);
}

#[test]
fn event_batch_declares_only_the_final_state() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            if state.count == 1 {
                for i in 0..2 { text("Invalid intermediate state").show(); }
            }
            text("Count: ${state.count}").show();
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: state.count + 1 };
        }
    "#;
    let mut view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    assert!(view.dispatch("single".into()).is_err());
    assert_eq!(view.state().count, 0);
    view.dispatch_batch(["first".into(), "second".into()])
        .unwrap();
    assert_eq!(view.state().count, 2);
    let tester = TreeTester::with_viewport(view, (360., 180.));
    assert!(tester.has_text("Count: 2"));
}

#[test]
fn host_reduction_commits_only_the_final_valid_snapshot() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            if state.count == 1 {
                for i in 0..2 { text("Duplicate").show(); }
            }
            text("Count: ${state.count}").show();
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: state.count + 1 };
        }
    "#;
    let mut view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    assert_eq!(
        view.dispatch_batch_with([], |_| unreachable!()).unwrap(),
        None::<()>
    );
    let effect = view
        .dispatch_batch_with(["inc".into()], |state| {
            assert_eq!(state.count, 1);
            state.count = 2;
            "load"
        })
        .unwrap();
    assert_eq!(effect, Some("load"));
    assert!(
        view.dispatch_batch_with(["inc".into(), "inc".into()], |state| {
            assert_eq!(state.count, 4);
            state.count = 1;
            "discard"
        })
        .is_err()
    );
    assert_eq!(view.state().count, 2);
    let tester = TreeTester::with_viewport(view, (360., 180.));
    assert!(tester.has_text("Count: 2"));
}

#[test]
fn memo_replays_keyed_children_and_invalidates_on_revision_or_removal() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            column().show() {
                if state.count != 3 {
                    memo(state.count / 2) {
                        for i in 0..2 {
                            keyed("${i}") { button("Row ${i} at ${state.count}", "inc").show(); };
                        }
                    };
                }
                text("Outside ${state.count}").show();
                button("Next", "inc").show();
            };
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: state.count + 1 };
        }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let mut t = TreeTester::with_viewport(view, (400., 400.));
    let first = t.expect("Row 0 at 0").id;
    t.click("Row 1 at 0");
    assert!(t.has_text("Outside 1"));
    assert_eq!(first, t.expect("Row 0 at 0").id);
    t.click("Row 0 at 0");
    assert_eq!(first, t.expect("Row 0 at 2").id);
    t.click("Next");
    assert!(t.has_text("Outside 3"));
    t.click("Next");
    assert!(t.has_text("Outside 4"));
    t.expect("Row 1 at 4");
}

#[test]
fn failed_declaration_and_reload_do_not_leak_cached_content() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            memo(0) { text("Item ${state.count}").show(); };
            if state.count == 1 {
                for i in 0..2 { text("Duplicate").show(); }
            }
        }
        pub fn update(state: Counter, action: str) -> Counter { return state; }
    "#;
    let mut view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    assert!(view.set_state(Counter { count: 1 }).is_err());
    view.set_state(Counter { count: 2 }).unwrap();
    let mut t = TreeTester::with_viewport(view, (300., 200.));
    assert!(t.has_text("Item 0"));
    t.update(|view| view.reload(&source.replace("Item", "New")).unwrap());
    assert!(t.has_text("New 2"));
}

#[test]
fn removed_memo_is_not_reused_when_the_same_revision_returns() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            if state.count != 1 {
                memo(0) { text("Item ${state.count}").show(); };
            }
            button("Next", "inc").show();
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: state.count + 1 };
        }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let mut t = TreeTester::with_viewport(view, (300., 200.));
    t.click("Next");
    assert!(!t.has_text("Item 0"));
    t.click("Next");
    assert!(t.has_text("Item 2"));
}

#[test]
fn memo_replaces_the_action_on_a_reused_button() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            memo(state.count) {
                button("Choose", "select-${state.count}").show();
            };
        }
        pub fn update(state: Counter, action: str) -> Counter {
            if action == "select-0" { return Counter { count: 1 }; }
            return Counter { count: 2 };
        }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let mut t = TreeTester::with_viewport(view, (300., 200.));
    t.click("Choose");
    assert_eq!(t.view().state().count, 1);
    t.click("Choose");
    assert_eq!(t.view().state().count, 2);
}

#[test]
fn cached_list_mounts_only_the_scroll_window_and_dispatches_visible_actions() {
    use plico_renderer::{Point, UiEvent, WheelDeltaMode, WheelEvent};

    let source = r#"
        pub fn view(state: Counter) -> void {
            memo(0) {
                each(30.0, 180.0) {
                    for i in 0..500 {
                        keyed("${i}") { button("Row ${i}", "inc").height(24.0).show(); };
                    }
                };
            };
            text("Clicks ${state.count}").show();
        }
        pub fn update(state: Counter, action: str) -> Counter {
            return Counter { count: state.count + 1 };
        }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let mut t = TreeTester::with_viewport(view, (300., 240.));
    assert!(t.find("Row 0").is_some());
    assert!(t.find("Row 52").is_none());
    assert!(t.semantics().nodes.len() < 32);
    t.send_event(UiEvent::Wheel(WheelEvent::new(
        Point::new(20., 20.),
        [0., 1500.],
        WheelDeltaMode::Pixel,
    )));
    t.frame();
    assert!(t.find("Row 0").is_none());
    let id = t.expect("Row 52").id;
    t.click("Row 52");
    assert!(t.has_text("Clicks 1"));
    assert_eq!(t.expect("Row 52").id, id);
    assert!(t.semantics().nodes.len() < 32);
    assert!(ScriptView::compile(&source.replace("30.0", "0.0"), Counter { count: 0 }).is_err());
}

#[test]
fn generated_builders_preserve_aliases_named_fields_and_chaining() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            column().size_full().padding_x(8.0)
                .shadow(UiColor::Muted, 1.0, 1.0, 4.0, 0.5).show() {
                text("Label").color(UiColor::Foreground).ellipsis(true).show();
                button("Apply", "apply").primary().border(1.0, UiColor::Accent)
                    .tooltip("Apply changes").disabled(false).show();
                checkbox("Enabled", true, "toggle").font_size(13.0).show();
                divider().show();
            }
        }
        pub fn update(state: Counter, action: str) -> Counter { return state; }
    "#;
    let view = ScriptView::compile(source, Counter { count: 0 }).unwrap();
    let tester = TreeTester::with_viewport(view, (360., 180.));
    tester.assert_texts(&["Label", "Apply"]);
}

#[test]
fn raw_properties_cannot_bypass_generated_builder_restrictions() {
    let source = r#"
        pub fn view(state: Counter) -> void {
            let spec = with_property(builder(UiKind::Text { content: "Text" }), UiProperty::Gap(8.0));
            __plico_declare(spec, false);
        }
        pub fn update(state: Counter, action: str) -> Counter { return state; }
    "#;
    assert!(matches!(
        ScriptView::compile(source, Counter { count: 0 }),
        Err(plico_tyle::ScriptError::Invalid { .. })
    ));
}
