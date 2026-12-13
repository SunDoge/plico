#[path = "../../../tests/support/key.rs"]
mod key_events;
#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use kurbo::Shape;
use plico::SvgAsset;
use plico_renderer::{
    FrameSource, Modifiers, PaintCommand, Point, PointerButton, PointerPhase, Scene,
    SemanticAction, SemanticRole, TextContext, UiEvent,
};
use plico_tree::prelude::*;
static ICON: SvgAsset = SvgAsset::new(
    r##"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18"><path d="M1 1h16v16H1Z" fill="#ffffff"/></svg>"##,
);
#[derive(Default)]
struct Demo {
    count: usize,
    disabled: bool,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            if button("Save")
                .primary()
                .disabled(self.disabled)
                .show_children(ui, |ui| {
                    svg(&ICON).size(18., 18.).show(ui);
                    text("Save content").show(ui);
                })
                .response
                .clicked()
            {
                self.count += 1;
            }
            button_base("Bare action").show_children(ui, |ui| {
                text("Bare content").show(ui);
            });
        });
    }
}
fn pointer(phase: PointerPhase, x: f64, y: f64) -> UiEvent {
    pointer_events::event(
        phase,
        Point { x, y },
        Some(PointerButton::Primary),
        if phase == PointerPhase::Down { 1 } else { 0 },
        Modifiers::empty(),
    )
}
fn key(value: &str) -> UiEvent {
    key_events::press(value, Modifiers::empty())
}
#[test]
fn clicking_an_svg_child_and_keyboard_activation_target_the_composite_parent() {
    let mut s = TreeSource::new(Demo::default());
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    let mut scene = Scene::new();
    s.render_frame(&mut scene, &mut tcx, (320, 200), 1.)
        .unwrap();
    let flattened = scene.flattened();
    let transform = flattened
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Svg { transform, .. } => Some(*transform),
            _ => None,
        })
        .unwrap();
    let kurbo::Point { x, y } = transform * kurbo::Point::new(9., 9.);
    s.handle_event(pointer(PointerPhase::Down, x, y));
    s.handle_event(pointer(PointerPhase::Up, x, y));
    s.prepare_layout(&mut tcx, 320, 200).unwrap();
    assert_eq!(s.view().count, 1);
    let save = s
        .semantics()
        .node_by_role(SemanticRole::Button, "Save", None)
        .unwrap()
        .id;
    assert_eq!(s.semantics().focus, Some(save));
    s.handle_event(key("Enter"));
    s.prepare_layout(&mut tcx, 320, 200).unwrap();
    assert_eq!(s.view().count, 2);
    s.handle_event(key("Tab"));
    let bare = s
        .semantics()
        .node_by_role(SemanticRole::Button, "Bare action", None)
        .unwrap()
        .id;
    assert_eq!(s.semantics().focus, Some(bare));
    s.update(|view| view.disabled = true);
    s.prepare_layout(&mut tcx, 320, 200).unwrap();
    assert!(!s.handle_semantic_action(SemanticAction::Click { target: save }));
    assert!(
        s.semantics()
            .node_by_role(SemanticRole::Label, "Save content", None)
            .unwrap()
            .disabled
    );
    assert_eq!(s.view().count, 2);
}
#[test]
fn headless_button_has_no_implicit_background_or_control_padding() {
    let mut s = TreeSource::new(Demo::default());
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    let mut scene = Scene::new();
    s.render_frame(&mut scene, &mut tcx, (320, 200), 1.)
        .unwrap();
    let semantics = s.semantics();
    let bounds = |label| {
        let [x0, y0, x1, y1] = semantics
            .node_by_role(SemanticRole::Button, label, None)
            .unwrap()
            .bounds;
        kurbo::Rect::new(x0.into(), y0.into(), x1.into(), y1.into())
    };
    let bare = bounds("Bare action");
    let save = bounds("Save");
    let commands = scene.flattened().commands;
    assert!(bare.height() < 36.);
    assert!(!commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { transform, shape, .. }
            if transform.transform_rect_bbox(shape.bounding_box()) == bare)
    }));
    let on_accent = plico_tree::style::resolve_color(s.tree.theme(), Color::OnAccent);
    assert!(commands.iter().any(|command| {
        matches!(command, PaintCommand::GlyphRun { transform, brush: peniko::Brush::Solid(color), .. }
            if *color == on_accent && save.contains(*transform * kurbo::Point::ORIGIN))
    }));
}
