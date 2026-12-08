use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct KitDemo {
    tab: usize,
    chip_active: bool,
    radio_choice: usize,
    tree_open: bool,
    select_idx: usize,
    popover_open: bool,
    selected_row: usize,
    step_value: f64,
    crumb_clicked: Option<usize>,
}

impl TreeView for KitDemo {
    #[rustfmt::skip]
    #[plico_tree::component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().padding(16.).gap(12.).show(ui, |ui| {
            tabs(&mut self.tab, &["Overview", "Data", "Overlays"]).show(ui);
            if let Some(idx) = breadcrumbs(&["Workspace", "Components", "Kit"]).show(ui) {
                self.crumb_clicked = Some(idx);
            }
            match self.tab {
                0 => {
                    panel(
                        Some("Controls"),
                        Some("Composed from owned builders"),
                        |ui| {
                            row().gap(8.).align(Align::Center).show(ui, |ui| {
                                if chip("Pinned", self.chip_active).show(ui) {
                                    self.chip_active = !self.chip_active;
                                }
                                tag("v2").show(ui);
                                avatar("Plico Labs").size(28.).show(ui);
                            });
                            radio_group(&mut self.radio_choice, &["Fast", "Balanced"]).horizontal().show(ui);
                            stepper(ui, "Workers", &mut self.step_value, 0. ..=8., 1.);
                            alert(ui, Tone::Info, "Ready", "Zero extra widget kinds.");
                        },
                    ).show(ui);
                }
                1 => {
                    let cols = [TableColumn::new("Name", 1.), TableColumn::new("State", 0.6)];
                    table_header(ui, &cols);
                    for (i, (name, state)) in [("Tree", "Active"), ("Renderer", "Ready")].into_iter().enumerate()
                    {
                        if table_row(ui, i, self.selected_row == i, &cols, &[name, state]) {
                            self.selected_row = i;
                        }
                    }
                    tree_item(ui, "src", false, Some(&mut self.tree_open), 0, |ui| {
                        tree_item(ui, "lib.rs", true, None, 1, |_| {});
                    });
                }
                _ => {
                    select(
                        "Release",
                        &mut self.select_idx,
                        &[
                            SelectOption::new("stable", 0, "Stable"),
                            SelectOption::new("beta", 1, "Beta"),
                            SelectOption::new("nightly", 2, "Nightly"),
                        ],
                    ).show(ui);
                    anchored_popover("Open Popover", &mut self.popover_open).width(280.).show(ui, |ui| {
                        text("Popover content").show(ui);
                    });
                    toast(ui, Tone::Success, "Saved");
                    empty_state("Nothing here", "Add items to begin.", None).show(ui);
                }
            }
        });
    }
}

#[test]
fn kit_controls_interact_end_to_end() {
    let mut t = TreeTester::with_viewport(KitDemo::default(), Size::new(800., 640.));

    // Overview tab: chip, radio, stepper, breadcrumbs
    t.click("Pinned");
    assert!(t.view().chip_active);
    t.click("Balanced");
    assert_eq!(t.view().radio_choice, 1);
    let [left, top, right, bottom] = t
        .semantics()
        .node_by_role(plico_renderer::SemanticRole::SpinButton, "Workers", None)
        .unwrap()
        .bounds;
    t.click_point((left + right) * 0.5, top + (bottom - top) * 0.25);
    assert_eq!(t.view().step_value, 1.);
    t.click("Workspace");
    assert_eq!(t.view().crumb_clicked, Some(0));

    // Data tab: table_row & tree_item
    t.click("Data");
    assert_eq!(t.view().tab, 1);
    t.click("Renderer");
    assert_eq!(t.view().selected_row, 1);
    assert!(!t.has_text("lib.rs"));
    t.click("Expand");
    assert!(t.view().tree_open);
    assert!(t.has_text("lib.rs"));

    // Overlays tab: select & popover with Escape dismiss
    t.click("Overlays");
    assert_eq!(t.view().tab, 2);
    t.click("Release");
    assert!(t.has_text("Nightly"));
    t.click("Nightly");
    assert_eq!(t.view().select_idx, 2);
    assert!(!t.has_text("Stable"));
    t.click("Open Popover");
    assert!(t.view().popover_open);
    assert!(t.has_text("Popover content"));
    t.press_key("Escape");
    assert!(!t.view().popover_open);
}

#[test]
fn button_base_clips_painted_children_to_its_rounded_outline() {
    use plico_renderer::PaintCommand;

    struct Card;
    impl TreeView for Card {
        fn show(&mut self, ui: &mut Ui<'_>) {
            button_base("Card")
                .size(100., 70.)
                .radius(14.)
                .clip(true)
                .show_children(ui, |ui| {
                    box_().size_full().background(Color::Accent).show(ui)
                });
        }
    }

    let t = TreeTester::with_viewport(Card, Size::new(100., 70.));
    let scene = t.scene.flattened();
    assert!(scene.commands.windows(3).any(|pass| matches!(
        pass,
        [
            PaintCommand::PushClip { .. },
            PaintCommand::Fill { .. },
            PaintCommand::PopLayer
        ]
    )));
}
