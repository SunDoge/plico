use plico::icons;
use plico_material::{self as m3, ButtonSize, MaterialTheme, Palette, Variant};
use plico_renderer::{SemanticRole::*, SemanticToggleState};
use plico_tree::{TreeTester, prelude::*};
use std::time::Duration;

#[derive(Default)]
struct Demo {
    theme: MaterialTheme,
    active: bool,
    checked: bool,
    chip: bool,
    disabled: bool,
    choice: usize,
    clicks: u32,
}

impl TreeView for Demo {
    fn theme(&self) -> Theme {
        self.theme.palette(self.active).theme
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let palette = self.theme.palette(self.active);
        palette.provide(ui, |ui| {
            column().align(Align::Start).show(ui, |ui| {
                if m3::button("Add").show(ui).clicked() {
                    self.clicks += 1;
                }
                if m3::button("Unavailable").disabled(true).show(ui).clicked() {
                    self.clicks += 10;
                }
                m3::icon_button("Reset", &icons::X).show(ui);
                m3::switch("Dark mode", &mut self.active).show(ui);
                m3::checkbox("Checked", &mut self.checked).show(ui);
                m3::checkbox("Disabled", &mut self.disabled)
                    .disabled(true)
                    .show(ui);
                m3::filter_chip("Filter", &mut self.chip).show(ui);
                m3::radio_group("Choose", &mut self.choice, &["First", "Second"]).show(ui);
            });
        });
    }
}

#[test]
fn controls_keep_independent_state_and_semantics() {
    let mut ui = TreeTester::new(Demo::default());
    ui.click_button("Add");
    ui.click_button("Unavailable");
    assert_eq!(ui.view().clicks, 1);
    assert!(ui.node(Button, "Unavailable").disabled);
    let [x, y, r, b] = ui.node_bounds(Button, "Reset");
    assert_eq!((r - x, b - y), (40., 40.));
    ui.click_button("Disabled");
    assert!(!ui.view().disabled);
    ui.click_button("Checked");
    ui.click_button("Filter");
    assert!(ui.view().chip && ui.view().checked);
    ui.click_button("Filter");
    assert!(!ui.view().chip && ui.view().checked);
    assert_eq!(
        ui.node(CheckBox, "Checked").states.checked,
        Some(SemanticToggleState::On)
    );
}

#[test]
fn switch_animates_without_changing_hit_area() {
    let mut ui = TreeTester::new(Demo::default());
    let bounds = ui.node_bounds(Switch, "Dark mode");
    ui.click_point(bounds[0] + 12., bounds[1] + 20.);
    assert!(ui.view().active);
    assert_eq!(
        ui.node(Switch, "Dark mode").states.checked,
        Some(SemanticToggleState::On)
    );
    assert!(ui.frame_pending());
    ui.advance(Duration::from_millis(50));
    assert_eq!(ui.node_bounds(Switch, "Dark mode"), bounds);
    ui.click_button("Dark mode");
    assert!(ui.settle_for(120, Duration::from_millis(16)));
    assert!(!ui.view().active);
    assert_eq!(ui.node_bounds(Switch, "Dark mode"), bounds);
}

#[test]
fn radio_group_moves_focus_with_selection() {
    let mut ui = TreeTester::new(Demo::default());
    ui.click_button("First");
    ui.press_key("ArrowDown");
    assert_eq!(ui.view().choice, 1);
    assert_eq!(
        ui.semantics().focus,
        Some(ui.node_id(RadioButton, "Second"))
    );
    ui.press_key("ArrowDown");
    assert_eq!(ui.view().choice, 0);
}

#[test]
fn generated_colors_and_nested_scopes() {
    let amber = MaterialTheme::from_seed(0xa76000, Variant::TonalSpot, f64::NAN);
    let violet = MaterialTheme::default();
    assert_ne!(amber.light.primary, violet.light.primary);
    assert_ne!(amber.light.primary, amber.dark.primary);
    assert_eq!(
        amber.light.primary,
        MaterialTheme::new(0xa76000).light.primary
    );
    struct Nested(MaterialTheme);
    impl TreeView for Nested {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.0.light.provide(ui, |ui| {
                self.0.dark.provide(ui, |ui| {
                    assert_eq!(Palette::of(ui).primary, self.0.dark.primary);
                });
                assert_eq!(Palette::of(ui).primary, self.0.light.primary);
                column().show(ui, |_| {});
            });
        }
    }
    TreeTester::new(Nested(amber));
}

#[test]
fn expressive_sizes_use_their_own_hit_bounds() {
    use ButtonSize::*;
    let sizes = [ExtraSmall, Small, Medium, Large, ExtraLarge];
    struct Scale([ButtonSize; 5]);
    impl TreeView for Scale {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                for (i, size) in self.0.into_iter().enumerate() {
                    ui.keyed(i, |ui| {
                        m3::button(&i.to_string()).size(size).square().show(ui);
                    });
                }
            });
        }
    }
    let ui = TreeTester::new(Scale(sizes));
    for (i, height) in [32., 40., 56., 96., 136.].into_iter().enumerate() {
        let [_, top, _, bottom] = ui.node_bounds(Button, &i.to_string());
        assert_eq!(bottom - top, height);
    }
}

#[test]
fn fab_and_progress_keep_their_accessible_names_and_geometry() {
    struct Status;
    impl TreeView for Status {
        #[component]
        fn show(&mut self, ui: &mut Ui) {
            column().align(Align::Start).show(ui, |ui| {
                m3::fab("Close", &icons::X).show(ui);
                m3::circular_progress("Loading", Some(0.75)).show(ui);
                m3::linear_progress("Sending", Some(0.5)).show(ui);
            });
        }
    }
    let ui = TreeTester::new(Status);
    let [x, y, r, b] = ui.node_bounds(Button, "Close");
    assert_eq!((r - x, b - y), (56., 56.));
    let [x, y, r, b] = ui.node_bounds(ProgressBar, "Loading");
    assert_eq!((r - x, b - y), (40., 40.));
    assert!(ui.node(ProgressBar, "Sending").label.is_some());
}
