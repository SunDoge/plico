use plico_markdown::ViewOptions;
use plico_markdown::{Stream, TaskChange};
use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerEvent, PointerPhase, SemanticAction, SemanticNode, SemanticRole, SemanticToggleState,
    TextContext, UiEvent,
};
use plico_tree::prelude::*;

struct Preview {
    stream: Stream,
    interactive: bool,
    apply: bool,
    events: Vec<TaskChange>,
}

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let mut changed = Vec::new();
        let mut on_task = |event| changed.push(event);
        self.stream.show_with_options(
            ui,
            ViewOptions {
                on_task: self.interactive.then_some(&mut on_task),
                ..ViewOptions::default()
            },
        );
        for event in changed {
            self.events.push(event);
            if self.apply {
                assert!(self.stream.apply_task(event));
            }
        }
    }
}

fn preview(input: &str, interactive: bool, apply: bool) -> (TreeSource<Preview>, TextContext) {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(input);
    stream.finish();
    let mut source = TreeSource::new(Preview {
        stream,
        interactive,
        apply,
        events: Vec::new(),
    });
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.prepare_layout(&mut text, 500, 400).unwrap();
    (source, text)
}

fn task(source: &TreeSource<Preview>, name: &str) -> SemanticNode {
    source
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::CheckBox, name, None)
        .unwrap_or_else(|| panic!("missing task {name:?}"))
        .clone()
}

fn press(source: &mut TreeSource<Preview>, name: &str) -> bool {
    source
        .handle_event(UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            name,
            Modifiers::empty(),
        )))
        .handled
}

fn pointer(source: &mut TreeSource<Preview>, x: f64, y: f64) {
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x, y },
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
    }
}

fn click(source: &mut TreeSource<Preview>, task: &SemanticNode) {
    let [l, t, r, b] = task.bounds.map(f64::from);
    pointer(source, (l + r) * 0.5, (t + b) * 0.5);
}

#[test]
fn pointer_semantics_and_keyboard_emit_source_changes_for_nested_tasks() {
    let input = "Intro\r\n\r\n- [ ] **First**\r\n  - [X] `Nested`\r\n\r\n> 2. [ ] Quoted\r\n";
    let (mut source, mut text) = preview(input, true, true);
    let first = task(&source, "First");
    let nested = task(&source, "Nested");
    let quoted = task(&source, "Quoted");
    assert_eq!(first.states.checked, Some(SemanticToggleState::Off));
    assert_eq!(nested.states.checked, Some(SemanticToggleState::On));
    assert!(!first.states.read_only);

    assert!(press(&mut source, "Tab"));
    assert_eq!(source.semantics().focus, Some(first.id));
    assert!(press(&mut source, " "));
    source.prepare_layout(&mut text, 500, 400).unwrap();
    assert_eq!(
        task(&source, "First").states.checked,
        Some(SemanticToggleState::On)
    );
    assert_eq!(source.semantics().focus, Some(first.id));

    assert!(press(&mut source, "Enter"));
    source.prepare_layout(&mut text, 500, 400).unwrap();
    assert!(source.handle_semantic_action(SemanticAction::Click { target: nested.id }));
    source.prepare_layout(&mut text, 500, 400).unwrap();
    click(&mut source, &quoted);
    source.prepare_layout(&mut text, 500, 400).unwrap();

    let events = source
        .view()
        .events
        .iter()
        .map(|event| (event.line, event.checked))
        .collect::<Vec<_>>();
    assert_eq!(events, [(3, true), (3, false), (4, false), (6, true)]);
    let new = input.replace("[X]", "[ ]").replace("> 2. [ ]", "> 2. [x]");
    assert_eq!(source.view().stream.received(), new);
    assert_eq!(source.view().stream.shown(), new);
    assert_eq!(
        task(&source, "Quoted").states.checked,
        Some(SemanticToggleState::On)
    );
}

#[test]
fn task_control_does_not_override_the_source_or_make_read_only_tasks_focusable() {
    let input = "- [ ] Alpha\r- [x] Bravo\r- [ ] Charlie\r";
    let (mut source, mut text) = preview(input, true, false);
    let charlie = task(&source, "Charlie");
    click(&mut source, &charlie);
    source.prepare_layout(&mut text, 500, 400).unwrap();
    let change = source.view().events[0];
    assert_eq!(change.line, 3);
    assert!(change.checked);
    assert_eq!(source.view().stream.received(), input);
    assert_eq!(
        task(&source, "Charlie").states.checked,
        Some(SemanticToggleState::Off)
    );

    let (mut read_only, mut text) = preview(input, false, false);
    let bravo = task(&read_only, "Bravo");
    assert!(bravo.states.read_only && !bravo.disabled);
    assert_eq!(bravo.states.checked, Some(SemanticToggleState::On));
    assert!(!read_only.handle_semantic_action(SemanticAction::Focus { target: bravo.id }));
    assert!(!read_only.handle_semantic_action(SemanticAction::Click { target: bravo.id }));
    click(&mut read_only, &bravo);
    press(&mut read_only, "Tab");
    read_only.prepare_layout(&mut text, 500, 400).unwrap();
    assert!(read_only.semantic_snapshot().unwrap().focus.is_none());
    assert_eq!(
        task(&read_only, "Bravo").states.checked,
        Some(SemanticToggleState::On)
    );

    let mut edited = String::from(input);
    assert!(change.apply_to(&mut edited));
    assert!(!change.apply_to(&mut edited));
    assert!(!change.apply_to(&mut String::from("no marker here")));
    assert!(edited.ends_with("- [x] Charlie\r"));
}

#[test]
fn checked_marker_stays_in_markdown_clipboard_but_out_of_selected_text() {
    let input = "- [ ] Alpha\n- [x] **Bravo**\n";
    let (mut source, mut text) = preview(input, true, true);
    let alpha = task(&source, "Alpha");
    click(&mut source, &alpha);
    source.prepare_layout(&mut text, 500, 400).unwrap();
    let [left, top, right, bottom] = source
        .semantics()
        .node_by_role(SemanticRole::Label, "Alpha", None)
        .unwrap()
        .bounds
        .map(f64::from);
    pointer(&mut source, (left + 10.).min(right), (top + bottom) * 0.5);
    let shortcut = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    for key in ["a", "c"] {
        let response = source.handle_event(UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            key,
            shortcut,
        )));
        if key == "c" {
            let Some(ClipboardRequest::WriteContent(data)) = response.clipboard else {
                panic!("copy must preserve Markdown formats");
            };
            assert_eq!(data.text.as_deref(), Some("Alpha\nBravo"));
            assert_eq!(
                data.formats["text/markdown"],
                b"- [x] Alpha\n- [x] **Bravo**"
            );
        }
    }
}
