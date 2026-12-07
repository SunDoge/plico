//! Application components are ordinary functions composed from Tree widgets.
use plico_example_icons as icons;
use plico_tree::{TreeTester, prelude::*};

#[component]
fn status_action(ui: &mut Ui<'_>, label: &str) -> Response {
    let metrics = ui.theme().metrics;
    button_base("Status action")
        .padding(f32::from(metrics.spacing) * 3.)
        .gap(f32::from(metrics.spacing) * 2.)
        .radius(f32::from(metrics.radius))
        .background(Color::Selection)
        .show_children(ui, |ui| {
            icon(&icons::FOLDER).color(Color::Muted).show(ui);
            text(label).color(Color::Accent).show(ui);
        })
        .response
}

#[derive(Default)]
struct Example {
    enabled: bool,
    saved: bool,
}

impl TreeView for Example {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            if button("Save").primary().show(ui).clicked() {
                self.saved = true;
            }
            if self.saved {
                text("Saved").show(ui);
            }
            status_action(ui, "Custom component");
            switch("Notifications", &mut self.enabled).show(ui);
            assert!(checkbox("Enabled", &mut self.enabled).show(ui).enabled());
            let count = 42;
            text_fmt(format_args!("Count: {count}")).font_size(18.).show(ui);
            let response = button_base("Inspect").gap(8.).show_children(ui, |ui| {
                icon(&icons::SEARCH).show(ui);
                text("Inspect project").show(ui);
                text("Details").color(Color::Muted).show(ui);
            });
            assert!(response.response.enabled());
        });
    }
}

fn main() {
    let mut view = TreeTester::new(Example::default());
    view.click("Save");
    assert!(view.has_text("Saved"));
    view.click("Notifications");
    assert!(view.view().enabled);
    assert_eq!(
        view.find("Enabled").unwrap().states.checked,
        Some(plico_renderer::SemanticToggleState::On),
    );
}
