//! Reusable application components composed from Tree widgets.
use plico_example_icons as icons;
use plico_tree::{TreeTester, prelude::*};

fn status_action(label: &str) -> impl Component<Response = Response> + '_ {
    component_view(move |ui| {
        let metrics = ui.theme().metrics;
        button_base(label)
            .padding(f32::from(metrics.spacing) * 3.)
            .gap(f32::from(metrics.spacing) * 2.)
            .radius(f32::from(metrics.radius))
            .background(Color::Selection)
            .show_children(ui, |ui| {
                icon(&icons::FOLDER).color(Color::Muted).show(ui);
                text(label).color(Color::Accent).show(ui);
            })
            .response
    })
}

#[derive(Default)]
struct Example {
    enabled: bool,
    saved: bool,
}

impl TreeView for Example {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            button("Save").primary().on_click(|| self.saved = true).show(ui);
            if self.saved {
                text("Saved").show(ui);
            }
            status_action("Custom component").show(ui);
            status_action("Another instance").show(ui);
            switch("Notifications", &mut self.enabled).show(ui);
            assert!(checkbox("Enabled", &mut self.enabled).show(ui).enabled());
            let count = 42;
            text_fmt(format_args!("Count: {count}")).font_size(18.).show(ui);
            let response = button_base("Inspect").gap(8.).show_children(ui, |ui| {
                icon(&icons::SEARCH).show(ui);
                text("Inspect project").show(ui);
                text("Details").color(Color::Muted).show(ui);
            });
            assert!(response.enabled());
        });
    }
}

fn main() {
    let mut view = TreeTester::new(Example::default());
    let first = view.expect("Custom component").id;
    let second = view.expect("Another instance").id;
    assert_ne!(first, second);
    view.click("Save");
    assert!(view.has_text("Saved"));
    assert_eq!(view.expect("Custom component").id, first);
    assert_eq!(view.expect("Another instance").id, second);
    view.click("Notifications");
    assert!(view.view().enabled);
    assert_eq!(
        view.expect("Enabled").states.checked,
        Some(plico_renderer::SemanticToggleState::On),
    );
}
