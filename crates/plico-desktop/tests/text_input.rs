use plico::prelude::*;
use plico_desktop::{HostView, Source};
use plico_renderer::{
    FrameSource, ImeEvent, KeyEvent, KeyLocation, KeyPhase, Modifiers, SemanticAction,
    SemanticRole, TextContext, UiEvent, WidgetImePurpose,
};
#[derive(Default)]
struct Form {
    ordinary: TextBuffer,
    secret: Option<TextBuffer>,
    submitted: bool,
}
impl HostView for Form {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let secret = self.secret.get_or_insert_with(TextBuffer::secret);
        column(cx).gap(8).children(|cx| {
            text_input(cx, "Email", &self.ordinary);
            if text_input(cx, "Password", secret).response().submitted() {
                self.submitted = true;
            }
        })
    }
}
fn key(value: &str, modifiers: Modifiers) -> UiEvent {
    UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: value.into(),
        code: value.into(),
        key_without_modifiers: value.into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers,
        repeat: false,
        synthetic: false,
    })
}
fn focus(s: &mut Source<Form>, label: &str) {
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
    impl HostView for Note {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            text_area(cx, "Note", &mut self.0).width(112.).lines(3, 3);
        }
    }
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.).unwrap();
    let mut source = Source::new(Note("abc שלום alpha beta gamma delta epsilon".into()));
    source.prepare_layout(&mut text, (300, 200)).unwrap();
    assert!(text.take_native_paragraph_error().is_none());
    let tree = source.semantics();
    let editor = tree
        .node_by_role(SemanticRole::TextInput, "Note", None)
        .unwrap();
    let document = &tree.input_text[&editor.id];
    let runs = document.visible.iter().flat_map(|range| &range.runs);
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
    let mut s = Source::new(Form::default());
    let mut tcx = TextContext::new();
    s.build_frame(&mut tcx, 400, 300);
    focus(&mut s, "Password");
    assert!(
        s.handle_event(UiEvent::TextInput("🌱synthetic-input".into()))
            .handled
    );
    s.build_frame(&mut tcx, 400, 300);
    assert_eq!(s.ime_state().unwrap().purpose, WidgetImePurpose::Password);
    assert_eq!(s.ime_state().unwrap().surrounding_text, "");
    // Engine snapshot secrecy is covered in plico/tests/text_input.rs; this
    // host test verifies that no retained paint fragment exposes the value.
    assert!(s.placed_nodes().iter().all(|p| p.paint.text.is_none()));
    s.handle_event(key("a", Modifiers::CONTROL));
    assert!(
        s.handle_event(key("c", Modifiers::CONTROL))
            .clipboard
            .is_none()
    );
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
    s.build_frame(&mut tcx, 400, 300);
    assert!(s.view().submitted);
    focus(&mut s, "Email");
    s.handle_event(UiEvent::TextInput("hello@example.invalid".into()));
    let response = s.handle_event(key(" ", Modifiers::empty()));
    assert!(!response.consume_key_text);
    s.handle_event(UiEvent::TextInput(" ".into()));
    assert_eq!(
        s.view().ordinary.text().as_deref(),
        Some("hello@example.invalid ")
    );
}
