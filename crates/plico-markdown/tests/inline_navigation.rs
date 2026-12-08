use plico_markdown::ViewOptions;
use plico_markdown::{RevealUnit, Stream};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
    PointerProperties, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

struct Preview {
    stream: Stream,
    opened: Vec<String>,
}

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.stream.show_with_options(
            ui,
            ViewOptions {
                on_open_url: Some(&mut |url| self.opened.push(url)),
                ..ViewOptions::default()
            },
        );
    }
}

fn preview(markdown: &str) -> TreeTester<Preview> {
    let mut stream = Stream::default();
    stream.unit = RevealUnit::AtOnce;
    stream.reduced_motion = true;
    stream.push(markdown);
    TreeTester::with_viewport(
        Preview {
            stream,
            opened: Vec::new(),
        },
        Size::new(400., 280.),
    )
}

fn caret(ui: &TreeTester<Preview>, label: &str, byte: usize) -> Point {
    let rect = ui.text_caret(label, byte).unwrap();
    Point {
        x: rect.x0 + 0.1,
        y: rect.center().y,
    }
}

fn opened_url(ui: &mut TreeTester<Preview>) -> String {
    ui.view_mut()
        .opened
        .pop()
        .expect("expected link activation")
}

fn send(source: &mut TreeSource<Preview>, value: &str, modifiers: Modifiers) {
    assert!(
        source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                value,
                modifiers
            )))
            .handled
    );
}

fn pointer(phase: PointerPhase, position: Point) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position,
        button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
        buttons: u32::from(phase != PointerPhase::Up),
        modifiers: Modifiers::empty(),
        properties: PointerProperties::default(),
    })
}

#[test]
fn links_keep_shared_paragraph_selection_and_only_activate_on_click() {
    let mut ui = preview("before [documentation](https://example.org) after");
    let shown = "before documentation after";
    let inside = caret(&ui, shown, 9);
    let outside = caret(&ui, shown, shown.len() - 1);
    ui.source.handle_event(pointer(PointerPhase::Down, inside));
    ui.source.handle_event(pointer(PointerPhase::Move, outside));
    ui.source.handle_event(pointer(PointerPhase::Up, outside));
    assert!(
        ui.view().opened.is_empty(),
        "dragging a link must not open it"
    );
    assert!(
        ui.source
            .selected_text()
            .unwrap()
            .contains("mentation afte")
    );

    let inside = caret(&ui, shown, 12);
    ui.source.handle_event(pointer(PointerPhase::Down, inside));
    ui.source.handle_event(pointer(PointerPhase::Move, outside));
    ui.source.handle_event(pointer(PointerPhase::Move, inside));
    ui.source.handle_event(pointer(PointerPhase::Up, inside));
    assert!(
        ui.view().opened.is_empty(),
        "returning after a drag must not open it"
    );

    ui.source.handle_event(pointer(PointerPhase::Down, outside));
    ui.source.handle_event(pointer(PointerPhase::Up, outside));
    assert!(ui.view().opened.is_empty());
}

#[test]
fn tabs_visit_inline_links_in_order_and_ignore_unsupported_destinations() {
    use plico_renderer::SemanticRole;
    let mut ui = preview(
        "See [one](https://one.example) and [two](https://two.example), [local](file:///tmp/bad), [script](javascript:alert(1)).",
    );
    let first = ui.source.semantics();
    let one = first
        .node_by_role(SemanticRole::Link, "one", None)
        .unwrap()
        .id;
    let two = first
        .node_by_role(SemanticRole::Link, "two", None)
        .unwrap()
        .id;
    assert_eq!(
        first
            .nodes
            .iter()
            .filter(|node| node.role == SemanticRole::Link)
            .count(),
        2
    );
    send(&mut ui.source, "Tab", Modifiers::empty());
    ui.frame();
    assert_eq!(ui.source.semantics().focus, Some(one));
    assert!(ui.scene.flattened().commands.iter().any(|command| {
        matches!(command, plico_renderer::PaintCommand::Stroke { brush, .. }
            if *brush == plico_tree::style::resolve_color(&ui.view().theme(), Color::Accent).into())
    }));
    send(&mut ui.source, "Enter", Modifiers::empty());
    assert_eq!(opened_url(&mut ui), "https://one.example");

    send(&mut ui.source, "Tab", Modifiers::empty());
    assert_eq!(ui.source.semantics().focus, Some(two));
    send(&mut ui.source, "Enter", Modifiers::empty());
    assert_eq!(opened_url(&mut ui), "https://two.example");
    send(&mut ui.source, "Tab", Modifiers::SHIFT);
    assert_eq!(ui.source.semantics().focus, Some(one));
}

#[test]
fn streamed_append_keeps_link_focus_and_replacement_rejects_stale_activation() {
    use plico_renderer::{SemanticAction, SemanticRole};

    let mut ui = preview("See [one](https://one.example)");
    let one = ui
        .source
        .semantics()
        .node_by_role(SemanticRole::Link, "one", None)
        .unwrap()
        .id;
    ui.source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Tab",
        Modifiers::empty(),
    )));
    ui.source
        .update(|view| view.stream.push(" and [two](https://two.example)"));
    ui.frame();
    assert_eq!(ui.source.semantics().focus, Some(one));
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target: one })
    );
    assert_eq!(opened_url(&mut ui), "https://one.example");

    ui.source.update(|view| {
        let mut replacement = Stream::default();
        replacement.reduced_motion = true;
        replacement.push("See [one](https://replacement.example)");
        replacement.finish();
        view.stream = replacement;
    });
    ui.frame();
    let current = ui
        .source
        .semantics()
        .node_by_role(SemanticRole::Link, "one", None)
        .unwrap()
        .id;
    assert_ne!(current, one);
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target: one })
    );
    assert!(ui.view().opened.is_empty());
}

#[test]
fn wrapped_inline_links_activate_from_later_lines() {
    let label = "an inline text link which naturally wraps over multiple lines";
    let mut ui = preview(&format!("Prefix [{label}](https://example.org) suffix"));
    ui.resize(135, 280);
    let shown = format!("Prefix {label} suffix");
    let first = caret(&ui, &shown, 9);
    let later = caret(&ui, &shown, shown.find("multiple").unwrap() + 2);
    assert!(later.y > first.y);
    ui.source.handle_event(pointer(PointerPhase::Down, later));
    ui.source.handle_event(pointer(PointerPhase::Up, later));
    assert_eq!(opened_url(&mut ui), "https://example.org");
}
