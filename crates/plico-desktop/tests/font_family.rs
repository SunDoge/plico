use plico_renderer::{SemanticRole, style::Paint, text::DEFAULT_UI_FONT_FAMILY};
use plico_tree::{Size, TreeTester, prelude::*};
use std::sync::Arc;

#[derive(Default)]
struct Demo {
    large: bool,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            text("Mixed 中文 🇯🇵")
                .font_size(if self.large { 22. } else { 14. })
                .show(ui);
            button("iiiiiiiiiiiiiiiiii").show(ui);
            text("Explicit serif").font_family("serif").show(ui);
        });
    }
}

fn requested_family(ui: &TreeTester<Demo>, family: Option<&str>) -> Arc<str> {
    let paint = Paint {
        text: Some("Mixed 中文 🇯🇵".into()),
        font_family: family.map(Arc::from),
        ..Default::default()
    };
    ui.text.paragraph_request(&paint, None).unwrap().family
}

fn button_width(ui: &TreeTester<Demo>) -> f32 {
    let semantics = ui.semantics();
    let bounds = semantics
        .node_by_role(SemanticRole::Button, "iiiiiiiiiiiiiiiiii", None)
        .unwrap()
        .bounds;
    bounds[2] - bounds[0]
}

#[test]
fn configured_fonts_survive_style_updates_and_switching_invalidates_measurement() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(500., 400.));
    assert_eq!(&*requested_family(&ui, None), DEFAULT_UI_FONT_FAMILY);
    ui.source.set_font_family("serif");
    ui.frame();
    assert!(ui.source.tree.last_layout_runs() > 0);
    assert_eq!(&*requested_family(&ui, None), "serif");
    let serif = button_width(&ui);
    let explicit = ui.text_bounds("Explicit serif").unwrap().width();
    ui.source.set_font_family("monospace");
    ui.frame();
    assert!(ui.source.tree.last_layout_runs() > 0);
    assert_eq!(&*requested_family(&ui, None), "monospace");
    assert_eq!(&*requested_family(&ui, Some("serif")), "serif");
    let mono = button_width(&ui);
    assert_eq!(ui.text_bounds("Explicit serif").unwrap().width(), explicit);
    assert_ne!(mono, serif);

    ui.source.update(|view| view.large = true);
    ui.frame();
    assert_eq!(&*requested_family(&ui, None), "monospace");
    assert_eq!(button_width(&ui), mono);

    ui.source.set_font_family("monospace");
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);

    ui.source.set_font_family(DEFAULT_UI_FONT_FAMILY);
    ui.frame();
    assert_eq!(&*requested_family(&ui, None), DEFAULT_UI_FONT_FAMILY);
}
