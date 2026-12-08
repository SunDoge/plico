use plico::TextSpan;
use plico_tree::{NodeId, TreeTester, prelude::*};

struct Panel {
    theme: Theme,
    width: f32,
    panel: Option<NodeId>,
    viewport: Option<NodeId>,
}

impl TreeView for Panel {
    fn theme(&self) -> Theme {
        self.theme
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        let (viewport, out) = column().size_full().align(Align::Start).show_id(ui, |ui| {
            column()
                .size(self.width, 40.)
                .background(Color::Panel)
                .show_id(ui, |ui| {
                    text("Stable").show(ui);
                })
                .0
        });
        self.panel = Some(out.inner);
        self.viewport = Some(viewport);
    }
}

#[test]
fn color_theme_reuses_layout_but_size_and_viewport_still_update() {
    let mut test = TreeTester::new(Panel {
        theme: Theme::default(),
        width: 100.,
        panel: None,
        viewport: None,
    });
    let panel = test.view().panel.unwrap();
    let viewport = test.view().viewport.unwrap();
    assert!(test.source.tree.last_layout_runs() > 0);

    let before = test.scene.clone();
    test.source.update(|view| view.theme.panel ^= 0x222222);
    test.frame();
    assert_ne!(test.scene.flattened(), before.flattened());
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    assert_eq!(test.source.tree.rect_of(panel).unwrap().width(), 100.);

    test.source.update(|view| view.width = 180.);
    test.frame();
    assert!(test.source.tree.last_layout_runs() > 0);
    assert_eq!(test.source.tree.rect_of(panel).unwrap().width(), 180.);

    test.resize(600, 500);
    assert!(test.source.tree.last_layout_runs() > 0);
    assert_eq!(
        test.source.tree.rect_of(viewport).unwrap().size(),
        (600., 500.).into()
    );
    assert_eq!(test.source.tree.rect_of(panel).unwrap().width(), 180.);
}

struct RichText {
    color: Color,
    weight: u16,
}

impl TreeView for RichText {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            text("Animated highlight")
                .spans(&[TextSpan {
                    range: 0..8,
                    weight: self.weight,
                    italic: false,
                    font_size_percent: None,
                    strikethrough: false,
                    color: Some(self.color),
                }])
                .show(ui);
        });
    }
}

#[test]
fn rich_text_color_animation_repaints_without_remeasurement() {
    let mut test = TreeTester::new(RichText {
        color: Color::Literal(0xff0000),
        weight: 400,
    });
    let bounds = test.text_bounds("Animated highlight").unwrap();
    let before = test.scene.clone();
    test.source
        .update(|view| view.color = Color::Literal(0x0000ff));
    test.frame();
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    assert_eq!(test.text_bounds("Animated highlight").unwrap(), bounds);
    assert_ne!(test.scene.flattened(), before.flattened());

    test.source.update(|view| view.weight = 700);
    test.frame();
    assert!(test.source.tree.last_layout_runs() > 0);
}
