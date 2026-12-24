use plico_renderer::SemanticRole;
use plico_tree::{TreeTester, prelude::*};
use plico_ui::{SelectionState, nova};

#[derive(Default)]
struct Controls {
    dark: bool,
    enabled: bool,
    value: String,
}

impl TreeView for Controls {
    fn theme(&self) -> Theme {
        nova::theme(self.dark)
    }

    #[rustfmt::skip]
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        nova::card().show(ui, |ui| {
            nova::sidebar_item("Account", SelectionState::Inactive, 0).show(ui);
            nova::field(text_input("Name", &mut self.value)).show(ui);
            nova::switch("Enabled", &mut self.enabled).show(ui);
            row().gap(8.).show(ui, |ui| {
                nova::button("Save").primary().show(ui);
                nova::button("Reset").ghost().show(ui);
                nova::icon_button("More").show_children(ui, |_| {});
            });
        });
    }
}

#[test]
fn nova_sizes_and_switch_hit_testing_survive_theme_changes() {
    let mut ui = TreeTester::new(Controls::default());
    let bounds = |ui: &TreeTester<Controls>| {
        ["Account", "Save", "Reset", "More"].map(|name| ui.node_bounds(SemanticRole::Button, name))
    };
    let base = bounds(&ui);
    for [_, top, _, bottom] in base {
        assert_eq!(bottom - top, 32.);
    }
    assert_eq!(base[3][2] - base[3][0], 32.);
    let [_, top, _, bottom] = ui.node_bounds(SemanticRole::TextInput, "Name");
    assert_eq!(bottom - top, 32.);
    let [l, t, r, b] = ui.node_bounds(SemanticRole::Switch, "Enabled");
    ui.click_point((l + r) / 2., (t + b) / 2.);
    assert!(ui.view().enabled);
    ui.view_mut().dark = true;
    ui.advance(std::time::Duration::from_millis(250));
    assert_eq!(bounds(&ui), base);
    let [l, t, r, b] = ui.node_bounds(SemanticRole::Switch, "Enabled");
    ui.click_point((l + r) / 2., (t + b) / 2.);
    assert!(!ui.view().enabled);
}
