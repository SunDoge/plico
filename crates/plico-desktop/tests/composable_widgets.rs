use kurbo::Shape;
use plico::SvgAsset;
use plico_tree::testing::prelude::*;
static ICON: SvgAsset = SvgAsset::new(
    r##"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18"><path d="M1 1h16v16H1Z" fill="#ffffff"/></svg>"##,
);
#[derive(Default)]
struct Demo {
    count: usize,
    disabled: bool,
}
impl TreeView for Demo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            if button("Save").primary().disabled(self.disabled).show_children(ui, |ui| {
                svg(&ICON).square(18.).show(ui);
                text("Save content").show(ui);
            }).clicked()
            {
                self.count += 1;
            }
            button_base("Bare action").child(text("Bare content")).show(ui);
        });
    }
}
fn key(value: &str) -> UiEvent {
    plico_renderer::testing::key_press(value, Modifiers::empty())
}
#[test]
fn clicking_an_svg_child_and_keyboard_activation_target_the_composite_parent() {
    let mut s = TreeTester::with_viewport(Demo::default(), (320., 200.));
    let flattened = s.scene.flattened();
    let transform = flattened
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Svg { transform, .. } => Some(*transform),
            _ => None,
        })
        .unwrap();
    let kurbo::Point { x, y } = transform * kurbo::Point::new(9., 9.);
    for event in UiEvent::click(Point { x, y }) {
        s.handle_event(event);
    }
    s.frame();
    assert_eq!(s.view().count, 1);
    let save = s.node_id(SemanticRole::Button, "Save");
    s.assert_focused(save);
    s.send_event(key("Enter"));
    assert_eq!(s.view().count, 2);
    s.handle_event(key("Tab"));
    // Tab must move focus even before painting another frame.
    let snapshot = s.source.semantics();
    let bare = snapshot.expect_node(SemanticRole::Button, "Bare action");
    assert_eq!(snapshot.focus, Some(bare.id));
    s.update(|view| view.disabled = true);
    assert!(!s.handle_action(SemanticAction::Click { target: save }));
    assert!(s.node(SemanticRole::Label, "Save content").disabled);
    assert_eq!(s.view().count, 2);
}
#[test]
fn headless_button_has_no_implicit_background_or_control_padding() {
    let s = TreeTester::with_viewport(Demo::default(), (320., 200.));
    let semantics = s.semantics();
    let bounds = |label| {
        let [x0, y0, x1, y1] = semantics.expect_node(SemanticRole::Button, label).bounds;
        kurbo::Rect::new(x0.into(), y0.into(), x1.into(), y1.into())
    };
    let bare = bounds("Bare action");
    let save = bounds("Save");
    let commands = s.scene.flattened().commands;
    assert!(bare.height() < 36.);
    assert!(!commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { transform, shape, .. }
            if transform.transform_rect_bbox(shape.bounding_box()) == bare)
    }));
    let on_accent = plico_tree::style::resolve_color(s.source.tree.theme(), Color::OnAccent);
    assert!(commands.iter().any(|command| {
        matches!(command, PaintCommand::GlyphRun { transform, brush: peniko::Brush::Solid(color), .. }
            if *color == on_accent && save.contains(*transform * kurbo::Point::ORIGIN))
    }));
}
