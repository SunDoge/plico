use plico_renderer::{SemanticRole, SemanticToggleState};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Choices {
    tab: usize,
    segment: usize,
    rtl: bool,
}

impl TreeView for Choices {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let direction = if self.rtl {
            plico::Direction::Rtl
        } else {
            plico::Direction::Ltr
        };
        ui.provide(direction, |ui| {
            column().size_full().align(Align::Start).show(ui, |ui| {
                column().width(180.).align(Align::Start).show(ui, |ui| {
                    button("Before").show(ui);
                    tabs(&mut self.tab, &["First", "Unavailable", "Third"])
                        .aria_label("Destination")
                        .disabled_indices(&[1])
                        .show(ui);
                    segmented(&mut self.segment, &["Day", "The full work week", "Month"])
                        .aria_label("Period")
                        .fill_equally()
                        .show(ui);
                    button("After").show(ui);
                });
            });
        });
    }
}

#[test]
fn tabs_have_one_tab_stop_and_move_focus_with_selection() {
    let mut ui = TreeTester::new(Choices::default());
    ui.click_button("Before");
    ui.press_key("Tab");
    let snapshot = ui.semantics();
    let first = snapshot
        .node_by_role(SemanticRole::Tab, "First", None)
        .unwrap()
        .id;
    let third = snapshot
        .node_by_role(SemanticRole::Tab, "Third", None)
        .unwrap()
        .id;
    assert_eq!(snapshot.focus, Some(first));

    ui.press_key("ArrowRight");
    assert_eq!(ui.view().tab, 2);
    assert_eq!(ui.semantics().focus, Some(third));

    ui.press_key("ArrowRight");
    assert_eq!(ui.view().tab, 0);
    assert_eq!(ui.semantics().focus, Some(first));

    ui.press_key("End");
    assert_eq!(ui.view().tab, 2);
    assert_eq!(ui.semantics().focus, Some(third));

    ui.press_key("Tab");
    let snapshot = ui.semantics();
    let first_segment = snapshot
        .node_by_role(SemanticRole::RadioButton, "Day", None)
        .unwrap();
    assert_eq!(snapshot.focus, Some(first_segment.id));
    assert_eq!(first_segment.states.checked, Some(SemanticToggleState::On));

    ui.press_key("ArrowDown");
    assert_eq!(ui.view().segment, 1);
    let snapshot = ui.semantics();
    let week = snapshot
        .node_by_role(SemanticRole::RadioButton, "The full work week", None)
        .unwrap();
    assert_eq!(snapshot.focus, Some(week.id));
    assert_eq!(week.states.checked, Some(SemanticToggleState::On));

    ui.press_key("Tab");
    let snapshot = ui.semantics();
    assert_eq!(
        snapshot.focus,
        snapshot
            .node_by_role(SemanticRole::Button, "After", None)
            .map(|node| node.id)
    );
}

#[test]
fn equal_segments_fit_narrow_groups_and_rtl_reverses_horizontal_keys() {
    let mut ui = TreeTester::with_viewport(
        Choices {
            rtl: true,
            ..Choices::default()
        },
        Size::new(240., 260.),
    );
    let snapshot = ui.semantics();
    let radios: Vec<_> = ["Day", "The full work week", "Month"]
        .map(|label| {
            snapshot
                .node_by_role(SemanticRole::RadioButton, label, None)
                .unwrap()
        })
        .to_vec();
    let width = radios[0].bounds[2] - radios[0].bounds[0];
    assert!(width > 0.);
    assert!(radios[0].bounds[0] > radios[2].bounds[0]);
    for radio in radios {
        assert!(
            (radio.bounds[2] - radio.bounds[0] - width).abs() <= 1.,
            "{:?} {width}",
            radio.bounds
        );
        assert!(radio.bounds[2] <= 180.);
    }

    ui.click("Day");
    ui.press_key("ArrowRight");
    assert_eq!(ui.view().segment, 2);
    ui.press_key("Home");
    assert_eq!(ui.view().segment, 0);
}

#[test]
fn vertical_radio_group_keeps_storage_order_in_rtl_and_skips_disabled_options() {
    struct Radios(usize);
    impl TreeView for Radios {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                ui.provide(plico::Direction::Rtl, |ui| {
                    radio_group(&mut self.0, &["First", "Disabled", "Last"])
                        .disabled_indices(&[1])
                        .aria_label("Quality")
                        .show(ui);
                });
                button("Outside").show(ui);
            });
        }
    }
    let mut tester = TreeTester::new(Radios(0));
    let get = |tester: &TreeTester<Radios>, label| {
        tester
            .semantics()
            .node_by_role(plico_renderer::SemanticRole::RadioButton, label, None)
            .unwrap()
            .clone()
    };
    let first = get(&tester, "First");
    let last = get(&tester, "Last");
    assert!(first.bounds[1] < last.bounds[1]);
    tester.press_key("Tab");
    assert_eq!(tester.semantics().focus, Some(first.id));
    tester.press_key("ArrowDown");
    assert_eq!(tester.view().0, 2);
    assert_eq!(tester.semantics().focus, Some(last.id));
    tester.press_key("Tab");
    let snapshot = tester.semantics();
    assert_eq!(
        snapshot.focus,
        snapshot
            .node_by_role(plico_renderer::SemanticRole::Button, "Outside", None)
            .map(|node| node.id)
    );
}

#[test]
fn radio_group_tabs_to_the_selection_and_wraps_keyboard_choices() {
    use plico_renderer::{FrameSource, SemanticAction};

    struct Sizes(usize);

    impl TreeView for Sizes {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                button("Before").show(ui);
                radio_group(&mut self.0, &["Small", "Medium", "Large"]).show(ui);
                button("After").show(ui);
            });
        }
    }

    let mut ui = TreeTester::with_viewport(Sizes(1), Size::new(720., 400.));
    let id = |ui: &TreeTester<Sizes>, role, label| {
        ui.semantics().node_by_role(role, label, None).unwrap().id
    };
    ui.press_key("Tab");
    assert_eq!(
        ui.semantics().focus,
        Some(id(&ui, SemanticRole::Button, "Before"))
    );
    ui.press_key("Tab");
    let medium = id(&ui, SemanticRole::RadioButton, "Medium");
    assert_eq!(ui.semantics().focus, Some(medium));
    ui.press_key("Tab");
    assert_eq!(
        ui.semantics().focus,
        Some(id(&ui, SemanticRole::Button, "After"))
    );

    ui.resize(400, 300);
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: medium })
    );
    ui.frame();
    for (key, expected, name) in [
        ("ArrowDown", 2, "Large"),
        ("ArrowRight", 0, "Small"),
        ("End", 2, "Large"),
        ("Home", 0, "Small"),
    ] {
        ui.press_key(key);
        assert_eq!(ui.view().0, expected);
        assert_eq!(
            ui.semantics().focus,
            Some(id(&ui, SemanticRole::RadioButton, name))
        );
    }
}
