use super::*;
use std::ops::Range;

struct Document;
impl TextInputClient for Document {
    fn snapshot(&self) -> TextInputSnapshot {
        TextInputSnapshot {
            surrounding: "x".into(),
            ..Default::default()
        }
    }
    fn edit(&self, _: TextClientEdit) {}
    fn ime_text_for_range(&self, range: Range<usize>) -> Option<String> {
        (range == (5000..5002)).then(|| "😀".into())
    }
    fn ime_bounds_for_range(&self, range: Range<usize>) -> Option<[f64; 4]> {
        match (range.start, range.end) {
            (5000, 5002) => Some([4., 8., 18., 24.]),
            (5002, 5002) => Some([18., 8., 18., 24.]),
            _ => None,
        }
    }
    fn ime_character_index_for_point(&self, [x, y]: [f64; 2]) -> Option<usize> {
        ((4. ..18.).contains(&x) && (8. ..24.).contains(&y)).then_some(5000)
    }
}

struct View(Arc<Document>, bool);
impl HostView for View {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).padding(10).children(|cx| {
            column(cx)
                .width(120.)
                .height(50.)
                .translate(15., 3.)
                .disabled(self.1)
                .text_input_client("Document", self.0.clone())
                .end();
        });
        button(cx).text("Done");
    }
}

#[test]
fn focused_client_serves_document_ranges_and_transformed_points_outside_the_surrounding_snapshot() {
    let mut source = Source::new(View(Arc::new(Document), false));
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, (320, 160)).unwrap();
    assert_eq!(source.ime_text_for_range(5000..5002), None);
    let tree = source.semantics();
    let field = tree
        .node_by_role(SemanticRole::TextInput, "Document", None)
        .unwrap();
    let button = tree
        .node_by_role(SemanticRole::Button, "Done", None)
        .unwrap();
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: field.id }));
    assert_eq!(source.ime_state().unwrap().surrounding_text, "x");
    assert_eq!(source.ime_text_for_range(5000..5002).as_deref(), Some("😀"));
    assert_eq!(source.ime_text_for_range(0..1), None);
    let [x, y, ..] = field.bounds.map(f64::from);
    assert_eq!(
        source.ime_bounds_for_range(5000..5002),
        Some([x + 4., y + 8., x + 18., y + 24.])
    );
    assert_eq!(
        source.ime_bounds_for_range(5002..5002),
        Some([x + 18., y + 8., x + 18., y + 24.])
    );
    let point = Point {
        x: x + 8.,
        y: y + 10.,
    };
    assert_eq!(source.ime_character_index_for_point(point), Some(5000));
    assert_eq!(source.ime_character_index_for_point(Point { x, y }), None);
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: button.id }));
    assert_eq!(source.ime_bounds_for_range(5000..5002), None);
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: field.id }));
    source.update(|view| view.1 = true);
    source.prepare_layout(&mut text, (320, 160)).unwrap();
    assert_eq!(source.ime_character_index_for_point(point), None);
}

#[test]
fn hosted_widget_queries_follow_slot_focus_and_content_origin() {
    use plico_renderer::{PaintContext, Widget};
    use plico_runtime::SurfaceSource;

    struct Slot;
    impl HostView for Slot {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).padding(17).children(|cx| {
                column(cx).key("surface").width(100.).height(48.).end();
            });
        }
    }
    struct Native;
    impl Widget for Native {
        fn paint(&mut self, _: &mut PaintContext<'_>) {}
        fn accepts_input(&self) -> bool {
            true
        }
        fn accepts_focus(&self) -> bool {
            true
        }
        fn accepts_text_input(&self) -> bool {
            true
        }
        fn ime_text_for_range(&self, range: Range<usize>) -> Option<String> {
            Document.ime_text_for_range(range)
        }
        fn ime_bounds_for_range(&self, range: Range<usize>) -> Option<[f32; 4]> {
            Document
                .ime_bounds_for_range(range)
                .map(|rect| rect.map(|v| v as f32))
        }
        fn ime_character_index_for_point(&self, point: Point) -> Option<usize> {
            Document.ime_character_index_for_point([point.x, point.y])
        }
    }
    let mut source = SurfaceSource::new(Slot, Native, "surface");
    source.build_frame(&mut TextContext::new(), 320, 160);
    let [x, y, ..] = source.viewport_rect().unwrap().map(f64::from);
    let point = Point {
        x: x + 5.,
        y: y + 12.,
    };
    assert_eq!(source.ime_text_for_range(5000..5002), None);
    source.handle_event(UiEvent::Pointer(PointerEvent {
        phase: PointerPhase::Down,
        position: point,
        button: Some(PointerButton::Primary),
        buttons: 1,
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    }));
    let reversed = Range {
        start: 5002,
        end: 5000,
    };
    assert_eq!(source.ime_text_for_range(reversed).as_deref(), Some("😀"));
    assert_eq!(
        source.ime_bounds_for_range(5000..5002),
        Some([x + 4., y + 8., x + 18., y + 24.])
    );
    assert_eq!(source.ime_character_index_for_point(point), Some(5000));
}
