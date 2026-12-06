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
    combo_open: bool,
    combo_pick: Option<usize>,
    palette_open: bool,
    palette_q: String,
    palette_sel: usize,
    palette_act: Option<usize>,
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
            combo_open: false,
            combo_pick: None,
            palette_open: false,
            palette_q: String::new(),
            palette_sel: 0,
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
            toggle_button(ui, "Bold", &mut self.bold);
            let [alpha, beta] = &mut self.checks;
            checkbox_group(
                ui,
                "Permissions",
                &mut [
                    CheckboxGroupItem::new("alpha", "Alpha", alpha),
                    CheckboxGroupItem::new("beta", "Beta", beta),
                ],
            );
            radio_group(ui, &["One", "Two"], &mut self.radio_idx);
            range_slider("Price", &mut self.low, &mut self.high, 0. ..=100.).show(ui);
            if let Some(idx) =
                action_menu("Actions", &mut self.menu_open).show(ui, &["Duplicate", "Archive"])
            {
                self.menu_pick = Some(idx);
            }
            if let Some(act) =
                split_button(ui, "Deploy", &["Staging", "Prod"], &mut self.split_open)
            {
                self.split_act = Some(act);
            }
            if let Some(idx) = combobox(ui, "Framework", &mut self.combo_q, &["Plico", "Vello", "Taffy"],
                &mut self.combo_open) {
                self.combo_pick = Some(idx);
            }
            if button("Open Palette").show(ui).clicked() {
                self.palette_open = true;
            }
            if let Some(idx) = command_palette(ui, &mut self.palette_open, &mut self.palette_q, &mut self.palette_sel,
                &["Toggle Theme", "Reload Window", "Open Settings"]) {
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
    assert!(t.view().palette_open);
    t.press_key("ArrowDown");
    t.press_key("Enter");
    assert_eq!(t.view().palette_act, Some(1));
    assert!(!t.view().palette_open);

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
