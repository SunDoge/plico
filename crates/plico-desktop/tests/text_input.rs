#[path = "../../../tests/support/key.rs"]
mod key_events;
use plico::TextBuffer;
use plico_renderer::{
    FrameSource, ImeEvent, Modifiers, PaintCommand, Scene, SemanticAction, SemanticRole,
    TextContext, UiEvent, WidgetImePurpose,
};
use plico_tree::prelude::*;
#[derive(Default)]
struct Form {
    ordinary: String,
    secret: Option<TextBuffer>,
    submitted: bool,
}
impl TreeView for Form {
    fn show(&mut self, ui: &mut Ui) {
        let secret = self.secret.get_or_insert_with(TextBuffer::secret);
        column().gap(8.).show(ui, |ui| {
            text_input("Email", &mut self.ordinary).show(ui);
            if password_input("Password", secret).show(ui).submitted() {
                self.submitted = true;
            }
        });
    }
}
fn key(value: &str, modifiers: Modifiers) -> UiEvent {
    key_events::press(value, modifiers)
}
fn focus(s: &mut TreeSource<Form>, label: &str) {
    let id = s
        .semantics()
        .node_by_role(SemanticRole::TextInput, label, None)
        .unwrap()
        .id;
    assert!(s.handle_semantic_action(SemanticAction::Focus { target: id }));
}

#[cfg(all(feature = "wgpu", target_os = "linux"))]
#[test]
#[ignore = "requires a working wgpu adapter and the Linux system text provider"]
fn native_paragraph_geometry_reaches_accessibility_for_wrapped_bidi_text() {
    struct Note(String);
    impl TreeView for Note {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                text_area("Note", &mut self.0)
                    .width(112.)
                    .height(72.)
                    .show(ui);
            });
        }
    }
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.).unwrap();
    let mut source = TreeSource::new(Note("abc שלום alpha beta gamma delta epsilon".into()));
    source.set_semantics_enabled(true);
    source
        .render_frame(&mut Scene::new(), &mut text, (300, 200), 1.)
        .unwrap();
    assert!(text.take_native_paragraph_error().is_none());
    let tree = source.semantics();
    let editor = tree
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap();
    let document = &tree.input_text[&editor.id];
    let runs = document.visible.iter().flat_map(|range| range.runs.iter());
    assert!(runs.clone().any(|run| run.ends_line && run.start > 0));
    assert!(runs.clone().any(|run| {
        run.value.contains("שלום")
            && run
                .geometry
                .as_ref()
                .is_some_and(|shape| shape.right_to_left)
    }));
    let mut lines = runs.filter_map(|run| run.geometry.as_ref().map(|shape| shape.bounds[1]));
    let first = lines.next().unwrap();
    assert!(lines.any(|top| top > first));
}

#[test]
fn native_events_mask_secret_ime_and_clipboard_and_submit_from_enter() {
    let mut s = TreeSource::new(Form::default());
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    focus(&mut s, "Password");
    assert!(
        s.handle_event(UiEvent::TextInput("🌱synthetic-input".into()))
            .handled
    );
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert_eq!(s.ime_state().unwrap().purpose, WidgetImePurpose::Password);
    assert_eq!(s.ime_state().unwrap().surrounding_text, "");
    let mut scene = Scene::new();
    s.render_frame(&mut scene, &mut tcx, (400, 300), 1.)
        .unwrap();
    let masked = s.view().secret.as_ref().unwrap().presentation().text;
    assert_eq!(masked, "•".repeat("🌱synthetic-input".chars().count()));
    let semantic = s.semantics();
    let password = semantic
        .node_by_role(SemanticRole::TextInput, "Password", None)
        .unwrap();
    assert!(password.value.is_none());
    assert!(!semantic.input_text.contains_key(&password.id));
    let [x0, y0, x1, y1] = password.bounds.map(f64::from);
    let bounds = kurbo::Rect::new(x0, y0, x1, y1);
    let flattened = scene.flattened();
    let mut masked_glyphs = Vec::new();
    for command in &flattened.commands {
        match command {
            PaintCommand::Paragraph { request, .. }
            | PaintCommand::MovingParagraph { request, .. } => {
                assert!(!request.text.contains("synthetic-input"));
            }
            PaintCommand::GlyphRun {
                transform, glyphs, ..
            } if bounds.contains(*transform * kurbo::Point::ORIGIN) => {
                masked_glyphs.extend(glyphs.iter().map(|glyph| glyph.id));
            }
            _ => {}
        }
    }
    assert_eq!(masked_glyphs.len(), masked.chars().count());
    assert!(masked_glyphs.windows(2).all(|pair| pair[0] == pair[1]));
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    s.handle_event(key("a", primary));
    assert!(s.handle_event(key("c", primary)).clipboard.is_none());
    s.handle_event(UiEvent::Paste("替换".into()));
    s.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "组合".into(),
        cursor: None,
    }));
    assert_eq!(
        s.view().secret.as_ref().unwrap().presentation().text,
        "••••"
    );
    s.handle_event(UiEvent::Ime(ImeEvent::Commit("确认".into())));
    assert!(
        s.handle_event(key("Enter", Modifiers::empty()))
            .consume_key_text
    );
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert!(s.view().submitted);
    focus(&mut s, "Email");
    s.handle_event(UiEvent::TextInput("hello@example.invalid".into()));
    let UiEvent::Key(mut space) = key(" ", Modifiers::empty()) else {
        unreachable!()
    };
    space.text = Some(" ".into());
    let response = s.handle_event(UiEvent::Key(space));
    assert!(!response.consume_key_text);
    s.handle_event(UiEvent::TextInput(" ".into()));
    assert_eq!(s.view().ordinary, "hello@example.invalid ");
}
