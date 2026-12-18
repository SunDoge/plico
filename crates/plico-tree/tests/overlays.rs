use plico_tree::{Size, TreeTester, prelude::*};

struct OverlaysApp {
    bold: bool,
    checks: [bool; 2],
    radio_idx: usize,
    low: f64,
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
    toasts: Vec<(Tone, String)>,
}

impl Default for OverlaysApp {
    fn default() -> Self {
        Self {
            bold: false,
            checks: [true, false],
            radio_idx: 0,
            low: 20.,
            high: 80.,
            menu_open: false,
            menu_pick: None,
            split_open: false,
            split_act: None,
            combo_q: String::new(),
            combo_pick: None,
            palette: CommandPalette::default(),
            palette_act: None,
            alert_open: false,
            alert_choice: None,
            toasts: vec![(Tone::Info, "Saved".into())],
        }
    }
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
            if button("Open Palette").show(ui).clicked() {
                self.palette.open = true;
            }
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
            if button("Delete Item").show(ui).clicked() {
                self.alert_open = true;
            }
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

    let mut t = TreeTester::with_viewport(OverlaysApp::default(), Size::new(800., 900.));
    t.press_key("Tab");
    let space = |t: &mut TreeTester<OverlaysApp>, phase, synthetic| {
        let mut key = KeyEvent::logical(phase, "Space", Default::default());
        key.synthetic = synthetic;
        t.source.dispatch(&mut t.text, UiEvent::Key(key));
        t.frame();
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
    let mut t = TreeTester::with_viewport(OverlaysApp::default(), Size::new(800., 900.));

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
    t.press_key("ArrowDown");
    t.press_key("Enter");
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
    use plico_renderer::{
        GesturePhase, Modifiers, Point, SemanticRole, UiEvent, WheelDeltaMode, WheelEvent,
    };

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
        Size::new(300., 200.),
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
    let event = UiEvent::Wheel(WheelEvent {
        position: Point { x: 150., y: 56. },
        delta_x: 0.,
        delta_y: 60.,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    });
    ui.source.dispatch(&mut ui.text, event);
    ui.frame();
    assert!(bounds(&ui, SemanticRole::Label, &message)[1] < body[1]);
    assert_eq!(bounds(&ui, SemanticRole::Button, "Save"), action);
    assert_eq!(bounds(&ui, SemanticRole::Label, "Background"), background);
}

#[test]
fn menu_search_cycles_matches_and_preserves_space_activation() {
    use plico_renderer::{KeyEvent, KeyPhase, Modifiers, UiEvent};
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

    let mut t = TreeTester::with_viewport(Menu::default(), Size::new(400., 300.));
    let focused = |tester: &TreeTester<Menu>, label| {
        let snapshot = tester.semantics();
        let id = snapshot
            .nodes
            .iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap()
            .id;
        assert_eq!(snapshot.focus, Some(id), "focus was expected on {label}");
    };
    t.click("Actions");
    focused(&t, "Italic");
    for label in ["Inspector", "Italic"] {
        t.press_key("i");
        focused(&t, label);
    }
    let shortcut = UiEvent::Key(KeyEvent::logical(KeyPhase::Down, "b", Modifiers::CONTROL));
    assert!(!t.source.dispatch(&mut t.text, shortcut).handled);
    focused(&t, "Italic");
    t.advance(Duration::from_secs(1));
    for key in ["N", "E", "W", "Space", "r", "é"] {
        let key = UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, Modifiers::SHIFT));
        assert!(t.source.dispatch(&mut t.text, key).consume_key_text);
        t.frame();
    }
    assert!(t.view().open);
    focused(&t, "New Révision");
    t.advance(Duration::from_secs(1));
    t.press_key("Space");
    assert_eq!(t.view().chosen, Some(3));
    assert!(!t.view().open);
    focused(&t, "Actions");
    t.press_key("ArrowUp");
    focused(&t, "New Révision");
    t.press_key("n");
    focused(&t, "New Rules");
    t.press_key("Escape");
    t.press_key("ArrowUp");
    t.press_key("Space");
    assert_eq!(t.view().chosen, Some(3), "reopening should clear typeahead");
    assert!(!t.view().open);
}

#[test]
fn split_button_keeps_one_tab_stop_and_attaches_its_menu_without_reflow() {
    use plico_renderer::{KeyEvent, KeyPhase, Modifiers, SemanticRole, UiEvent};

    #[derive(Default)]
    struct Split {
        open: bool,
    }

    impl TreeView for Split {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().padding(15.).gap(10.).width(240.).show(ui, |ui| {
                button("Before").show(ui);
                split_button("Deploy", &mut self.open).show(ui, &["Staging", "Production"]);
                button("After").show(ui);
            });
        }
    }

    let mut t = TreeTester::with_viewport(Split::default(), Size::new(420., 360.));
    let node = |tester: &TreeTester<Split>, label| {
        tester
            .semantics()
            .nodes
            .iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap()
            .clone()
    };
    let after = node(&t, "After");
    let main = t
        .semantics()
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::Button && node.label.as_deref() == Some("Deploy"))
        .unwrap()
        .clone();
    let arrow = node(&t, "More options");
    t.click_button("Before");
    t.press_key("Tab");
    assert_eq!(t.semantics().focus, Some(main.id));
    t.press_key("ArrowRight");
    assert_eq!(t.semantics().focus, Some(arrow.id));
    t.press_key("Tab");
    assert_eq!(t.semantics().focus, Some(after.id));
    t.click_button("Before");
    t.press_key("Tab");
    t.press_key("ArrowLeft");
    assert_eq!(t.semantics().focus, Some(main.id));
    let alt_down = UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "ArrowDown",
        Modifiers::ALT,
    ));
    assert!(t.source.dispatch(&mut t.text, alt_down).handled);
    t.frame();
    let panel = t
        .semantics()
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::Menu)
        .unwrap()
        .bounds;
    assert_eq!(node(&t, "After").bounds, after.bounds);
    assert!(panel[1] >= arrow.bounds[3]);
    assert_eq!(t.semantics().focus, Some(node(&t, "Staging").id));
    t.press_key("Escape");
    assert!(!t.view().open);
    assert_eq!(t.semantics().focus, Some(arrow.id));
}

#[test]
fn rtl_split_button_mirrors_navigation_and_can_disable_only_its_main_action() {
    struct Split {
        open: bool,
        action_disabled: bool,
    }

    impl TreeView for Split {
        fn show(&mut self, ui: &mut Ui<'_>) {
            ui.provide(plico::Direction::Rtl, |ui| {
                split_button("Publish", &mut self.open)
                    .action_disabled(self.action_disabled)
                    .show(ui, &["Schedule"]);
            });
        }
    }

    let mut t = TreeTester::with_viewport(
        Split {
            open: false,
            action_disabled: false,
        },
        Size::new(360., 280.),
    );
    let snapshot = t.semantics();
    let primary = snapshot
        .nodes
        .iter()
        .find(|node| {
            node.role == plico_renderer::SemanticRole::Button
                && node.label.as_deref() == Some("Publish")
        })
        .unwrap();
    let arrow = snapshot
        .nodes
        .iter()
        .find(|node| node.label.as_deref() == Some("More options"))
        .unwrap();
    assert!(arrow.bounds[2] <= primary.bounds[0]);
    t.press_key("Tab");
    assert_eq!(t.semantics().focus, Some(primary.id));
    t.press_key("ArrowLeft");
    assert_eq!(t.semantics().focus, Some(arrow.id));

    t.view_mut().action_disabled = true;
    t.frame();
    t.press_key("ArrowRight");
    assert_eq!(t.semantics().focus, Some(arrow.id));
    t.press_key("ArrowDown");
    assert!(t.view().open);
}

#[test]
fn pointer_events_show_and_hide_a_tooltip_from_an_anchor_descendant_without_redeclaring() {
    use plico_renderer::{Point, PointerEvent, PointerPhase, SemanticRole, UiEvent};
    use std::time::Duration;

    #[derive(Default)]
    struct Tooltips {
        declarations: usize,
    }

    impl TreeView for Tooltips {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.declarations += 1;
            column().size_full().padding(20.).show(ui, |ui| {
                column()
                    .size(140., 40.)
                    .group("Tooltip anchor")
                    .tooltip("Open the project")
                    .show(ui, |ui| {
                        button("Open").show(ui);
                    });
            });
        }
    }

    let mut tester = TreeTester::new(Tooltips::default());
    let open = tester.find("Open").unwrap().bounds;
    let declarations = tester.view().declarations;
    let tip_bounds = |tester: &TreeTester<Tooltips>| {
        tester
            .semantics()
            .nodes
            .iter()
            .find(|node| node.role == SemanticRole::Tooltip)
            .expect("tooltip is an accessible description")
            .bounds
    };
    let send_move = |tester: &mut TreeTester<Tooltips>, x: f64, y: f64| {
        tester.source.dispatch(
            &mut tester.text,
            UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Move,
                position: Point { x, y },
                button: None,
                buttons: 0,
                modifiers: Default::default(),
                properties: Default::default(),
            }),
        );
        tester.frame();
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
    assert_eq!(tester.view().declarations, declarations);
}

#[test]
fn custom_tooltip_escapes_its_scroll_clip_and_passes_pointer_input_through() {
    #[derive(Default)]
    struct CustomTooltip {
        clicked: bool,
    }

    impl TreeView for CustomTooltip {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                self.clicked |= button("Behind tooltip")
                    .absolute(20., 5.)
                    .size(130., 40.)
                    .show(ui)
                    .clicked();
                scroll().absolute(20., 55.).size(160., 80.).show(ui, |ui| {
                    let (anchor, _) = button_base("Anchor")
                        .size(100., 35.)
                        .custom_tooltip(
                            "Description",
                            plico::drawing::Rect::new(0., -50., 110., -10.),
                        )
                        .show_children_id(ui, |ui| text("Anchor").show(ui));
                    if ui.tooltip_open(anchor) {
                        ui.tooltip_layer(anchor, |ui| {
                            button("Decorative only").size_full().show(ui);
                        });
                    }
                });
            });
        }
    }

    let mut ui = TreeTester::new(CustomTooltip::default());
    ui.source.dispatch(
        &mut ui.text,
        plico_renderer::UiEvent::Pointer(plico_renderer::PointerEvent {
            phase: plico_renderer::PointerPhase::Move,
            position: plico_renderer::Point { x: 60., y: 65. },
            button: None,
            buttons: 0,
            modifiers: Default::default(),
            properties: Default::default(),
        }),
    );
    ui.frame();

    let roles = ui.semantics();
    let tooltip = roles
        .nodes
        .iter()
        .find(|node| {
            node.role == plico_renderer::SemanticRole::Tooltip
                && node.label.as_deref() == Some("Description")
        })
        .unwrap();
    assert_eq!(tooltip.bounds, [20., 5., 130., 45.]);
    assert!(ui.find("Decorative only").is_none());

    let glyph_runs = ui
        .scene
        .flattened()
        .commands
        .iter()
        .filter(|command| matches!(command, plico_renderer::PaintCommand::GlyphRun { .. }))
        .count();
    assert_eq!(glyph_runs, 3);
    ui.click_point(60., 25.);
    assert!(ui.view().clicked);
}

#[test]
fn an_anchor_relayout_keeps_the_cached_popover_at_the_same_position() {
    struct View {
        label: &'static str,
        open: bool,
    }

    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().padding(48.).show(ui, |ui| {
                anchored_popover("Details", &mut self.open)
                    .trigger(button(self.label).size(180., 30.))
                    .motion(plico::Motion::None)
                    .show(ui, |ui| text("Popover body").show(ui));
            });
        }
    }

    let mut tester = TreeTester::new(View {
        label: "Open",
        open: true,
    });
    let before = tester.find("Details").unwrap().bounds;
    let layouts = tester.source.tree.overlay_layout_runs();
    tester.view_mut().label = "Open with a longer label";
    tester.source.request_rebuild();
    tester.frame();

    assert_eq!(tester.find("Details").unwrap().bounds, before);
    assert_eq!(tester.source.tree.overlay_layout_runs(), layouts);
}

#[test]
fn preview_waits_then_allows_crossing_the_gap_and_dismissal() {
    use plico_renderer::{Point, PointerEvent, PointerPhase, UiEvent};
    use std::time::Duration;
    struct Example;
    impl TreeView for Example {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                let (id, _) = button("Trigger").size(100., 40.).show_id(ui);
                preview_card("Details", id).show(ui, |ui| {
                    text("Preview body").show(ui);
                    button("Open").show(ui);
                });
            });
        }
    }
    let mut t = TreeTester::with_viewport(Example, Size::new(640., 480.));
    let hover = |t: &mut TreeTester<Example>, x, y| {
        t.source.dispatch(
            &mut t.text,
            UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Move,
                position: Point { x, y },
                button: None,
                buttons: 0,
                modifiers: Default::default(),
                properties: Default::default(),
            }),
        );
        t.frame();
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
