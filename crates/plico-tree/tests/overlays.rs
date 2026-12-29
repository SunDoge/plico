use plico_tree::testing::prelude::*;

#[test]
fn toast_viewport_anchors_in_its_parent_and_holds_over_card_and_close() {
    let mut host = ToastHost::default();
    host.add(Toast::message("Saved"));
    let mut t = TreeTester::render_with((640., 400.), host, |host, ui| {
        column().size_full().show(ui, |ui| {
            if button("Save again").show(ui).clicked() {
                host.add(Toast::message("Saved"));
            }
            toast_viewport(host).interaction_ms(120).show(ui);
        });
    });
    t.advance(Duration::from_millis(120));
    let [x, y, right, bottom] = t.node_bounds(SemanticRole::Button, "Close toast");
    assert!(
        x > 560. && y > 330. && right < 640. && bottom < 400.,
        "{x} {y} {right} {bottom}"
    );
    for left in [x - 100., x + 5.] {
        t.move_pointer(left, y + 5.);
        t.advance(Duration::from_secs(10));
        assert_eq!(t.view().model.len(), 1);
    }
    t.click_button("Close toast");
    assert!(t.view().model.is_empty());
    t.advance(Duration::from_millis(150));
    assert!(t.find("Close toast").is_none());
    assert!(!t.frame_pending());

    t.set_reduced_motion(true);
    t.click_button("Save again");
    assert_eq!(
        t.node_bounds(SemanticRole::Button, "Close toast"),
        [x, y, right, bottom]
    );
    assert!(!t.frame_pending());
    t.click_button("Close toast");
    t.frame();
    assert!(t.find("Close toast").is_none());
}

#[derive(plico::Defaults)]
struct OverlaysApp {
    bold: bool,
    #[initial([true, false])]
    checks: [bool; 2],
    radio_idx: usize,
    #[initial(20.)]
    low: f64,
    #[initial(80.)]
    high: f64,
    menu_open: bool,
    menu_pick: Option<usize>,
    split_open: bool,
    split_act: Option<SplitAction>,
    combo_q: String,
    combo_pick: Option<usize>,
    palette: CommandPalette,
    palette_act: Option<String>,
    alert_open: bool,
    alert_choice: Option<AlertChoice>,
    #[initial(vec![(Tone::Info, "Saved".into())])]
    toasts: Vec<(Tone, String)>,
}

impl TreeView for OverlaysApp {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        scroll().size_full().padding(16.).gap(12.).show(ui, |ui| {
            toggle_button("Bold", &mut self.bold).show(ui);
            let [alpha, beta] = &mut self.checks;
            checkbox_group(
                ui,
                "Permissions",
                &mut [
                    CheckboxGroupItem::new("alpha", "Alpha", alpha),
                    CheckboxGroupItem::new("beta", "Beta", beta),
                ],
            );
            radio_group(&mut self.radio_idx, &["One", "Two"]).show(ui);
            range_slider("Price", &mut self.low, &mut self.high, 0. ..=100.).show(ui);
            let actions = ["Duplicate", "Archive"];
            let items = actions.map(|label| MenuItem::new(label, label));
            if let Some(command) = menu("Actions", &mut self.menu_open).show(ui, &items) {
                self.menu_pick = actions.iter().position(|&label| label == command);
            }
            if let Some(act) = split_button("Deploy", &mut self.split_open).primary().menu_label("Deploy menu")
                .show(ui, &["Staging", "Prod"])
            {
                self.split_act = Some(act);
            }
            if let Some(idx) =
                combobox("Framework", &mut self.combo_q, &["Plico", "Vello", "Taffy"]).show(ui).chosen
            {
                self.combo_pick = Some(idx);
            }
            button("Open Palette").on_click(|| self.palette.open = true).show(ui);
            if let Some(idx) = command_palette(
                ui,
                &mut self.palette,
                &[
                    CommandItem::new("theme", "Toggle Theme"),
                    CommandItem::new("reload", "Reload Window"),
                    CommandItem::new("settings", "Open Settings"),
                ],
            ) {
                self.palette_act = Some(idx);
            }
            button("Delete Item").on_click(|| self.alert_open = true).show(ui);
            if let Some(c) = alert_dialog(ui, &mut self.alert_open, "Confirm Delete", "This cannot be undone.",
                &["Cancel", "Confirm"].map(AlertButton::new)) {
                self.alert_choice = Some(c);
            }
            toast_host(ui, &mut self.toasts);
        });
    }
}

#[test]
fn synthesized_key_release_disarms_a_toggle_without_activating_it() {
    use plico_renderer::{KeyEvent, KeyPhase, UiEvent};

    let mut t = TreeTester::with_viewport(OverlaysApp::default(), (800., 900.));
    t.press_key("Tab");
    let space = |t: &mut TreeTester<OverlaysApp>, phase, synthetic| {
        let mut key = KeyEvent::logical(phase, "Space", Default::default());
        key.synthetic = synthetic;
        t.dispatch_event(UiEvent::Key(key));
    };
    space(&mut t, KeyPhase::Down, false);
    space(&mut t, KeyPhase::Up, true);
    assert!(!t.view().bold);
    space(&mut t, KeyPhase::Up, false);
    assert!(!t.view().bold);
    space(&mut t, KeyPhase::Down, false);
    space(&mut t, KeyPhase::Up, false);
    assert!(t.view().bold);
}

#[test]
fn selection_and_overlay_family_works() {
    let mut t = TreeTester::with_viewport(OverlaysApp::default(), (800., 900.));

    t.click("Bold");
    assert!(t.view().bold);
    t.click("Beta");
    assert_eq!(t.view().checks, [true, true]);
    t.click("Two");
    assert_eq!(t.view().radio_idx, 1);

    // Menu button
    t.click("Actions");
    t.click("Archive");
    assert_eq!(t.view().menu_pick, Some(1));

    // Split button
    t.click("Deploy");
    assert_eq!(t.view().split_act, Some(SplitAction::Primary));
    t.click("Deploy menu");
    t.click("Prod");
    assert_eq!(t.view().split_act, Some(SplitAction::Menu(1)));

    // Combobox filter + pick
    t.focus_input("Framework");
    t.type_text("vel");
    t.press_key("Enter");
    assert_eq!(t.view().combo_pick, Some(1));
    assert_eq!(t.view().combo_q, "Vello");

    // Command palette keyboard nav + Enter
    t.click("Open Palette");
    assert!(t.view().palette.open);
    t.press_keys(&["ArrowDown", "Enter"]);
    assert_eq!(t.view().palette_act.as_deref(), Some("reload"));
    assert!(!t.view().palette.open);

    // Alert dialog confirm
    t.click("Delete Item");
    assert!(t.view().alert_open);
    t.click("Confirm");
    assert_eq!(t.view().alert_choice, Some(AlertChoice::Action(1)));
    assert!(!t.view().alert_open);

    // Toast dismiss
    assert_eq!(t.view().toasts.len(), 1);
    t.click("Dismiss toast 0");
    assert!(t.view().toasts.is_empty());
}

#[test]
fn a_short_alert_scrolls_its_message_without_moving_its_actions_or_the_page() {
    use plico_renderer::{Point, SemanticRole, UiEvent};

    struct View {
        open: bool,
        message: String,
    }

    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().size_full().show(ui, |ui| {
                text("Background").show(ui);
                box_().height(700.).show(ui);
            });
            alert_dialog(
                ui,
                &mut self.open,
                "Confirm",
                &self.message,
                &[AlertButton::new("Save")],
            );
        }
    }

    let message = "A long message to verify that only the body scrolls. ".repeat(30);
    let mut ui = TreeTester::with_viewport(
        View {
            open: true,
            message: message.clone(),
        },
        (300., 200.),
    );
    let bounds = |ui: &TreeTester<View>, role, label: &str| {
        ui.semantics()
            .nodes
            .iter()
            .find(|node| node.role == role && node.label.as_deref() == Some(label))
            .unwrap_or_else(|| panic!("missing {role:?} with label {label}"))
            .bounds
    };
    let action = bounds(&ui, SemanticRole::Button, "Save");
    let panel = bounds(&ui, SemanticRole::AlertDialog, "Confirm");
    assert!(action[3] <= panel[3]);
    let body = bounds(&ui, SemanticRole::Label, &message);
    let background = bounds(&ui, SemanticRole::Label, "Background");
    let event = UiEvent::scroll_pixels(Point::new(150., 56.), [0., 60.]);
    ui.dispatch_event(event);
    assert!(bounds(&ui, SemanticRole::Label, &message)[1] < body[1]);
    assert_eq!(bounds(&ui, SemanticRole::Button, "Save"), action);
    assert_eq!(bounds(&ui, SemanticRole::Label, "Background"), background);
}

#[test]
fn menu_search_cycles_matches_and_preserves_space_activation() {
    use plico_renderer::{Modifiers, UiEvent};
    use std::time::Duration;

    #[derive(Default)]
    struct Menu {
        open: bool,
        chosen: Option<usize>,
    }

    impl TreeView for Menu {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let labels = ["Italic", "Inspector", "New Rules", "New Révision"];
            let items = labels.map(|label| MenuItem::new(label, label));
            if let Some(chosen) = menu("Actions", &mut self.open).show(ui, &items) {
                self.chosen = labels.iter().position(|&label| label == chosen);
            }
        }
    }

    let mut t = TreeTester::with_viewport(Menu::default(), (400., 300.));
    t.click("Actions");
    t.assert_focused(t.expect("Italic").id);
    for label in ["Inspector", "Italic"] {
        t.press_key("i");
        t.assert_focused(t.expect(label).id);
    }
    let shortcut = UiEvent::key_down("b", Modifiers::CONTROL);
    assert!(!t.dispatch_without_frame(shortcut).handled);
    t.assert_focused(t.expect("Italic").id);
    t.advance(Duration::from_secs(1));
    for key in ["N", "E", "W", "Space", "r", "é"] {
        let key = UiEvent::key_down(key, Modifiers::SHIFT);
        assert!(t.dispatch_without_frame(key).consume_key_text);
        t.frame();
    }
    assert!(t.view().open);
    t.assert_focused(t.expect("New Révision").id);
    t.advance(Duration::from_secs(1));
    t.press_key("Space");
    assert_eq!(t.view().chosen, Some(3));
    assert!(!t.view().open);
    t.assert_focused(t.expect("Actions").id);
    t.press_key("ArrowUp");
    t.assert_focused(t.expect("New Révision").id);
    t.press_key("n");
    t.assert_focused(t.expect("New Rules").id);
    t.press_keys(&["Escape", "ArrowUp", "Space"]);
    assert_eq!(t.view().chosen, Some(3), "reopening should clear typeahead");
    assert!(!t.view().open);
}

#[test]
fn split_button_keeps_one_tab_stop_and_attaches_its_menu_without_reflow() {
    use plico_renderer::{Modifiers, SemanticRole, UiEvent};

    let mut t = TreeTester::render_with((420., 360.), false, |open, ui| {
        column().padding(15.).gap(10.).width(240.).show(ui, |ui| {
            button("Before").show(ui);
            split_button("Deploy", open).show(ui, &["Staging", "Production"]);
            button("After").show(ui);
        });
    });
    let after = t.expect("After");
    let main = t.node(SemanticRole::Button, "Deploy");
    let arrow = t.expect("More options");
    t.click_button("Before");
    t.press_key("Tab");
    t.assert_focused(main.id);
    t.press_key("ArrowRight");
    t.assert_focused(arrow.id);
    t.press_key("Tab");
    t.assert_focused(after.id);
    t.click_button("Before");
    t.press_keys(&["Tab", "ArrowLeft"]);
    t.assert_focused(main.id);
    let alt_down = UiEvent::key_down("ArrowDown", Modifiers::ALT);
    t.dispatch_without_frame(alt_down).assert_handled();
    t.frame();
    let panel = t
        .semantics()
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::Menu)
        .unwrap()
        .bounds;
    assert_eq!(t.expect("After").bounds, after.bounds);
    assert!(panel[1] >= arrow.bounds[3]);
    t.assert_focused(t.expect("Staging").id);
    t.press_key("Escape");
    assert!(!t.view().model);
    t.assert_focused(arrow.id);
}

#[test]
fn rtl_split_button_mirrors_navigation_and_can_disable_only_its_main_action() {
    #[derive(Default)]
    struct Split {
        open: bool,
        action_disabled: bool,
    }

    impl TreeView for Split {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            ui.provide(Direction::Rtl, |ui| {
                split_button("Publish", &mut self.open).action_disabled(self.action_disabled).show(ui, &["Schedule"]);
            });
        }
    }

    let mut t = TreeTester::with_viewport(Split::default(), (360., 280.));
    let primary = t.node(SemanticRole::Button, "Publish");
    let arrow = t.expect("More options");
    assert!(arrow.bounds[2] <= primary.bounds[0]);
    t.press_key("Tab");
    t.assert_focused(primary.id);
    t.press_key("ArrowLeft");
    t.assert_focused(arrow.id);

    t.view_mut().action_disabled = true;
    t.frame();
    t.press_key("ArrowRight");
    t.assert_focused(arrow.id);
    t.press_key("ArrowDown");
    assert!(t.view().open);
}

#[test]
fn pointer_events_show_and_hide_a_tooltip_from_an_anchor_descendant_without_redeclaring() {
    use plico_renderer::{Point, SemanticRole, UiEvent};
    use std::time::Duration;

    #[rustfmt::skip]
    fn draw_tooltip(declarations: &mut usize, ui: &mut Ui<'_>) {
        *declarations += 1;
        column().size_full().padding(20.).child(
            column().size(140., 40.).group("Tooltip anchor").tooltip("Open the project").child(button("Open")),
        ).show(ui);
    }

    let mut tester = TreeTester::new(TestState::new(0, draw_tooltip));
    let open = tester.expect("Open").bounds;
    let declarations = tester.view().model;
    let tip_bounds = |tester: &TreeTester<TestState<usize>>| {
        tester
            .semantics()
            .nodes
            .iter()
            .find(|node| node.role == SemanticRole::Tooltip)
            .expect("tooltip is an accessible description")
            .bounds
    };
    let send_move = |tester: &mut TreeTester<TestState<usize>>, x: f64, y: f64| {
        tester.dispatch_event(UiEvent::mouse_move(Point { x, y }));
    };
    assert_eq!(tip_bounds(&tester), [0.; 4]);
    send_move(
        &mut tester,
        f64::from((open[0] + open[2]) * 0.5),
        f64::from((open[1] + open[3]) * 0.5),
    );
    tester.advance(Duration::from_millis(599));
    assert_eq!(tip_bounds(&tester), [0.; 4]);
    tester.advance(Duration::from_millis(1));
    let tip = tip_bounds(&tester);
    assert!(tip[2] > tip[0] && tip[3] > tip[1]);

    send_move(&mut tester, 650., 500.);
    assert_eq!(tip_bounds(&tester), [0.; 4]);
    assert_eq!(tester.view().model, declarations);
}

#[test]
fn custom_tooltip_escapes_its_scroll_clip_and_passes_pointer_input_through() {
    #[rustfmt::skip]
    fn custom_tooltip(clicked: &mut bool, ui: &mut Ui<'_>) {
        column().size_full().show(ui, |ui| {
            *clicked |= button("Behind tooltip").absolute(20., 5.).size(130., 40.).show(ui).clicked();
            scroll().absolute(20., 55.).size(160., 80.).show(ui, |ui| {
                let (anchor, _) = button_base("Anchor").size(100., 35.).custom_tooltip("Description",
                    plico::drawing::Rect::new(0., -50., 110., -10.)).show_children_id(ui, |ui| text("Anchor").show(ui));
                if ui.tooltip_open(anchor) {
                    ui.tooltip_layer(anchor, |ui| {
                        button("Decorative only").size_full().show(ui);
                    });
                }
            });
        });
    }

    let mut ui = TreeTester::new(TestState::new(Default::default(), custom_tooltip));
    ui.dispatch_event(UiEvent::mouse_move(Point::new(60., 65.)));

    let tooltip = ui.node(SemanticRole::Tooltip, "Description");
    assert_eq!(tooltip.bounds, [20., 5., 130., 45.]);
    assert!(ui.find("Decorative only").is_none());

    let glyph_runs = ui
        .scene
        .count_commands(|command| matches!(command, PaintCommand::GlyphRun { .. }));
    assert_eq!(glyph_runs, 3);
    ui.click_point(60., 25.);
    assert!(ui.view().model);
}

#[test]
fn an_anchor_relayout_keeps_the_cached_popover_at_the_same_position() {
    struct View {
        label: &'static str,
        open: bool,
    }

    impl TreeView for View {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().padding(48.).show(ui, |ui| {
                anchored_popover("Details", &mut self.open).trigger(button(self.label).size(180., 30.))
                    .motion(plico::Motion::None).child(text("Popover body")).show(ui);
            });
        }
    }

    let mut tester = TreeTester::new(View {
        label: "Open",
        open: true,
    });
    let before = tester.expect("Details").bounds;
    let layouts = tester.source.tree.overlay_layout_runs();
    tester.view_mut().label = "Open with a longer label";
    tester.source.request_rebuild();
    tester.frame();

    assert_eq!(tester.expect("Details").bounds, before);
    assert_eq!(tester.source.tree.overlay_layout_runs(), layouts);
}

#[test]
fn preview_waits_then_allows_crossing_the_gap_and_dismissal() {
    use plico_renderer::{Point, UiEvent};
    use std::time::Duration;
    #[component]
    fn show(ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            let (id, _) = button("Trigger").size(100., 40.).show_id(ui);
            preview_card("Details", id).show(ui, |ui| {
                text("Preview body").show(ui);
                button("Open").show(ui);
            });
        });
    }
    let mut t = TreeTester::render((640., 480.), show);
    let hover = |t: &mut TreeTester<TestView>, x, y| {
        t.dispatch_event(UiEvent::mouse_move(Point { x, y }));
    };
    hover(&mut t, 20., 20.);
    t.advance(Duration::from_millis(599));
    assert!(!t.has_text("Preview body"));
    t.advance(Duration::from_millis(1));
    assert!(t.has_text("Preview body"));
    t.advance(Duration::from_millis(180));
    let panel = t.text_bounds("Preview body").unwrap().center();
    hover(&mut t, 20., 44.);
    t.advance(Duration::from_millis(200));
    hover(&mut t, panel.x, panel.y);
    t.advance(Duration::from_millis(400));
    assert!(t.has_text("Preview body"));
    hover(&mut t, 620., 460.);
    t.advance(Duration::from_millis(301));
    t.advance(Duration::from_millis(180));
    assert!(!t.has_text("Preview body"));
}
