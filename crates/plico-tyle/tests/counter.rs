use plico_tree::{Size, TreeTester};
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
    let mut tester = TreeTester::with_viewport(view, Size::new(360., 180.));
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
    let mut tester = TreeTester::with_viewport(view, Size::new(360., 180.));
    tester.click("Try");
    assert_eq!(tester.view().state().count, 0);
    assert!(tester.view().error().is_some());
    assert!(tester.has_text("Try"));
}

fn button_id(tester: &TreeTester<ScriptView<Counter>>, label: &str) -> u64 {
    tester
        .semantics()
        .nodes
        .iter()
        .find(|node| node.label.as_deref() == Some(label))
        .unwrap()
        .id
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
    let mut tester = TreeTester::with_viewport(view, Size::new(360., 320.));
    let first = button_id(&tester, "First");
    let second = button_id(&tester, "Second");
    assert_ne!(first, second);
    tester.click("Toggle condition");
    assert!(tester.has_text("Conditional"));
    assert_eq!(button_id(&tester, "First"), first);
    assert_eq!(button_id(&tester, "Second"), second);
    tester.click("Toggle condition");
    assert!(!tester.has_text("Conditional"));
    assert_eq!(button_id(&tester, "First"), first);
    assert_eq!(button_id(&tester, "Second"), second);
}

#[test]
fn keyed_list_retains_identity_when_reordered() {
    let source = r#"
        fn order(state: Counter) -> Array<i64> {
            if state.count == 0 { return Array<i64>(1, 2, 3); }
            return Array<i64>(3, 2, 1);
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
    let mut tester = TreeTester::with_viewport(view, Size::new(360., 320.));
    let first = button_id(&tester, "Item 1");
    let third = button_id(&tester, "Item 3");
    tester.click("Reverse");
    assert_eq!(button_id(&tester, "Item 1"), first);
    assert_eq!(button_id(&tester, "Item 3"), third);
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
    let mut tester = TreeTester::with_viewport(view, Size::new(360., 320.));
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
    let tester = TreeTester::with_viewport(view, Size::new(360., 180.));
    assert!(tester.has_text("Count: 2"));
}
