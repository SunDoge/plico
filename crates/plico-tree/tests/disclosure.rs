use plico_tree::testing::prelude::*;
use plico_tree::widgets::DisclosurePose;

#[rustfmt::skip]
fn draw_details(open: &mut bool, ui: &mut Ui<'_>) {
    column().align(Align::Start).padding(12.).show(ui, |ui| {
        collapsible("Details", open).child(button("Inside").height(80.)).show(ui);
        button("After").show(ui);
    });
}

fn after_y(ui: &TreeTester<TestState<bool>>) -> f32 {
    ui.node_bounds(SemanticRole::Button, "After")[1]
}

#[test]
fn sampled_accordion_transfers_height_without_playback_history() {
    #[rustfmt::skip]
    fn draw_accordion(progress: &mut f32, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            accordion().plain_rows(42.).show(ui, |ui| {
                accordion_item("First", &mut false).at_pose(DisclosurePose {
                    extent: 1. - *progress,
                    opacity: 1. - *progress,
                }).child(button("Closed content").height(80.)).show(ui);
                accordion_item("Second", &mut true).at_pose(DisclosurePose {
                    extent: *progress,
                    opacity: *progress,
                }).child(button("Open content").height(80.)).show(ui);
            });
            button("After").show(ui);
        });
    }
    let mut test = TreeTester::render_with((800., 600.), 0.5, draw_accordion);
    let y =
        |test: &TreeTester<TestState<f32>>, label| test.node_bounds(SemanticRole::Button, label)[1];
    let middle = y(&test, "Second");
    let after = y(&test, "After");
    test.semantics()
        .expect_absent(SemanticRole::Button, "Closed content");
    assert!(!test.frame_pending());
    test.set_model(1.);
    assert!(y(&test, "Second") < middle);
    assert_eq!(y(&test, "After"), after);
    test.set_model(0.5);
    assert_eq!(y(&test, "Second"), middle);
    assert!(!test.frame_pending());
}

#[test]
fn disclosure_reverses_from_the_current_height_and_reduced_motion_settles_immediately() {
    let mut ui = TreeTester::render_with((400., 360.), false, draw_details);
    let closed = after_y(&ui);
    ui.click("Details");
    assert_eq!(after_y(&ui), closed);
    assert!(ui.frame_pending());
    ui.advance(Duration::from_millis(80));
    let partial = after_y(&ui);
    assert!(partial > closed && partial < closed + 80.);
    ui.click("Details");
    assert_eq!(after_y(&ui), partial);
    ui.semantics().expect_absent(SemanticRole::Button, "Inside");
    ui.advance(Duration::from_millis(30));
    let reversing = after_y(&ui);
    assert!(reversing < partial && reversing > closed);
    ui.click("Details");
    assert_eq!(after_y(&ui), reversing);

    ui.send_event(UiEvent::WindowMetrics(
        WindowMetrics::default().with_reduced_motion(true),
    ));
    assert!(!ui.frame_pending());
    assert_eq!(after_y(&ui), closed + 80.);
    ui.click("Details");
    assert_eq!(after_y(&ui), closed);
    assert!(!ui.frame_pending());
}

#[test]
fn accordion_arrows_skip_disabled_headers_and_leave_panel_tab_order_intact() {
    #[rustfmt::skip]
    fn draw_headers(last_open: &mut bool, ui: &mut Ui<'_>) {
        accordion().show(ui, |ui| {
            accordion_item("First", &mut true).child(button("Inside first")).show(ui);
            accordion_item("Disabled", &mut true).disabled(true).child(button("Inside disabled")).show(ui);
            accordion_item("Last", last_open).child(button("Inside last")).show(ui);
        });
    }
    let mut ui = TreeTester::render_with((400., 360.), false, draw_headers);
    let focused = |ui: &TreeTester<TestState<bool>>, name| {
        let semantics = ui.semantics();
        let node = semantics.expect_node(SemanticRole::Button, name);
        assert_eq!(semantics.focus, Some(node.id), "expected focus on {name}");
    };
    ui.semantics()
        .expect_absent(SemanticRole::Button, "Inside disabled");
    for (key, target) in [
        ("Tab", "First"),
        ("ArrowUp", "First"),
        ("ArrowDown", "Last"),
        ("ArrowDown", "Last"),
        ("Home", "First"),
        ("End", "Last"),
        ("Home", "First"),
        ("Tab", "Inside first"),
        ("Tab", "Last"),
    ] {
        ui.press_key(key);
        focused(&ui, target);
    }
    ui.press_key("Space");
    ui.advance(Duration::from_millis(200));
    ui.press_key("Tab");
    focused(&ui, "Inside last");

    ui.set_model(false);
    focused(&ui, "Last");
}
