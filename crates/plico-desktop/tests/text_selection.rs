#[path = "../../../tests/support/key.rs"]
mod key_events;
#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use plico_renderer::{
    ClipboardRequest, FrameSource, Modifiers, PaintCommand, Point, PointerButton, PointerPhase,
    Scene, SemanticRole, TextContext, UiEvent,
};
use plico_tree::prelude::*;
#[derive(Default)]
struct Document {
    suffix: bool,
    replace: bool,
    hidden: bool,
    input: String,
}
impl TreeView for Document {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .width(300.)
            .align(Align::Start)
            .gap(12.)
            .show(ui, |ui| {
                text_input("Search", &mut self.input).show(ui);
                if !self.hidden {
                    column().selectable(true).gap(10.).show(ui, |ui| {
                        text(if self.replace {
                            "Replaced"
                        } else {
                            "First 中文 paragraph"
                        })
                        .show(ui);
                        text(if self.suffix {
                            "Second paragraph appended"
                        } else {
                            "Second paragraph"
                        })
                        .show(ui);
                    });
                }
                column().selectable(true).show(ui, |ui| {
                    text("Separate document").show(ui);
                });
                text("Not selectable").show(ui);
            });
    }
}
fn pointer(phase: PointerPhase, x: f64, y: f64) -> UiEvent {
    pointer_events::event(
        phase,
        Point { x, y },
        matches!(phase, PointerPhase::Down | PointerPhase::Up).then_some(PointerButton::Primary),
        1,
        Modifiers::empty(),
    )
}
fn key(value: &str) -> UiEvent {
    key_events::press(
        value,
        if value == "Escape" {
            Modifiers::empty()
        } else if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        },
    )
}
fn origin(s: &mut TreeSource<Document>, prefix: &str) -> [f64; 2] {
    let bounds = s
        .semantics()
        .nodes
        .iter()
        .find(|node| {
            node.role == SemanticRole::Label
                && node
                    .label
                    .as_deref()
                    .is_some_and(|label| label.starts_with(prefix))
        })
        .unwrap()
        .bounds;
    [
        f64::from(bounds[0]) + 1.,
        f64::from((bounds[1] + bounds[3]) * 0.5),
    ]
}

fn frame(s: &mut TreeSource<Document>, tcx: &mut TextContext) -> Scene {
    let mut scene = Scene::new();
    s.render_frame(&mut scene, tcx, (500, 400), 1.).unwrap();
    scene
}

fn highlights(s: &mut TreeSource<Document>, tcx: &mut TextContext) -> usize {
    let color = plico_tree::style::resolve_color(s.tree.theme(), Color::Selection);
    frame(s, tcx).flattened().commands.iter().filter(|command| {
        matches!(command, PaintCommand::Fill { brush: peniko::Brush::Solid(fill), .. } if *fill == color)
    }).count()
}

#[test]
fn cross_paragraph_drag_reverse_copy_select_all_and_clear() {
    let mut s = TreeSource::new(Document::default());
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    let a = origin(&mut s, "First");
    let b = origin(&mut s, "Second");
    s.handle_event(pointer(PointerPhase::Down, a[0], a[1]));
    s.handle_event(pointer(PointerPhase::Move, b[0] + 45., b[1]));
    s.handle_event(pointer(PointerPhase::Up, b[0] + 45., b[1]));
    frame(&mut s, &mut tcx);
    let selected = s.selected_text().unwrap();
    assert!(selected.starts_with("First 中文 paragraph\n"));
    assert!(highlights(&mut s, &mut tcx) >= 2);
    assert_eq!(
        s.handle_event(key("c")).clipboard,
        Some(ClipboardRequest::Write(selected.clone()))
    );
    s.handle_event(pointer(PointerPhase::Down, b[0] + 45., b[1]));
    s.handle_event(pointer(PointerPhase::Move, a[0], a[1]));
    s.handle_event(pointer(PointerPhase::Up, a[0], a[1]));
    assert_eq!(s.selected_text().unwrap(), selected);
    s.handle_event(key("a"));
    frame(&mut s, &mut tcx);
    assert_eq!(
        s.selected_text().unwrap(),
        "First 中文 paragraph\nSecond paragraph"
    );
    assert!(!s.selected_text().unwrap().contains("Separate"));
    s.handle_event(key("Escape"));
    frame(&mut s, &mut tcx);
    assert!(s.selected_text().is_none());
    assert_eq!(highlights(&mut s, &mut tcx), 0);
}
#[test]
fn append_preserves_selection_replacement_and_unmount_clear_it() {
    let mut s = TreeSource::new(Document::default());
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    let a = origin(&mut s, "First");
    s.handle_event(pointer(PointerPhase::Down, a[0], a[1]));
    s.handle_event(pointer(PointerPhase::Up, a[0], a[1]));
    s.handle_event(key("a"));
    s.update(|view| view.suffix = true);
    frame(&mut s, &mut tcx);
    assert_eq!(
        s.selected_text().unwrap(),
        "First 中文 paragraph\nSecond paragraph"
    );
    s.update(|view| view.replace = true);
    frame(&mut s, &mut tcx);
    assert!(s.selected_text().is_none());
    let a = origin(&mut s, "Replaced");
    s.handle_event(pointer(PointerPhase::Down, a[0], a[1]));
    s.handle_event(key("a"));
    s.update(|view| view.hidden = true);
    frame(&mut s, &mut tcx);
    assert!(s.selected_text().is_none());
}
#[test]
fn clicking_blank_space_clears_highlights_without_node_changes() {
    let mut s = TreeSource::new(Document::default());
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    let a = origin(&mut s, "First");
    s.handle_event(pointer(PointerPhase::Down, a[0], a[1]));
    s.handle_event(pointer(PointerPhase::Up, a[0], a[1]));
    s.handle_event(key("a"));
    frame(&mut s, &mut tcx);
    assert!(highlights(&mut s, &mut tcx) > 0);

    let response = s.handle_event(pointer(PointerPhase::Down, 450., 350.));
    assert!(response.request_redraw);
    frame(&mut s, &mut tcx);
    assert!(s.selected_text().is_none());
    assert_eq!(highlights(&mut s, &mut tcx), 0);
}
#[test]
fn ordinary_labels_do_not_select_and_input_keeps_its_own_shortcuts() {
    let mut s = TreeSource::new(Document::default());
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    let a = origin(&mut s, "Not selectable");
    s.handle_event(pointer(PointerPhase::Down, a[0], a[1]));
    s.handle_event(key("a"));
    assert!(s.selected_text().is_none());
    let input = s
        .semantics()
        .node_by_role(plico_renderer::SemanticRole::TextInput, "Search", None)
        .unwrap()
        .id;
    s.handle_semantic_action(plico_renderer::SemanticAction::Focus { target: input });
    s.handle_event(UiEvent::TextInput("editable".into()));
    s.handle_event(key("a"));
    assert_eq!(
        s.handle_event(key("c")).clipboard,
        Some(ClipboardRequest::Write("editable".into()))
    );
}
