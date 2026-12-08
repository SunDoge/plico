use plico_markdown::Stream;
use plico_markdown::ViewOptions;
use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerEvent, PointerPhase, SemanticAction, SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

struct Preview(Stream);
impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        scroll().size_full().show(ui, |ui| {
            self.0.show_with_options(
                ui,
                ViewOptions {
                    on_open_url: Some(&mut |_| {
                        panic!("a footnote must not reach the link callback")
                    }),
                    ..ViewOptions::default()
                },
            );
        });
    }
}

fn preview(markdown: &str, finish: bool) -> TreeTester<Preview> {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(markdown);
    if finish {
        stream.finish();
    }
    TreeTester::with_viewport(Preview(stream), Size::new(440., 200.))
}

fn y(ui: &TreeTester<Preview>, label: &str) -> f64 {
    ui.text_bounds(label)
        .unwrap_or_else(|| panic!("missing {label:?}"))
        .y0
}

fn key(name: &str, modifiers: Modifiers) -> UiEvent {
    UiEvent::Key(KeyEvent::logical(KeyPhase::Down, name, modifiers))
}

#[test]
fn definitions_number_in_source_order_and_move_to_the_footer() {
    let paragraph = "Read [2] then [1].";
    let input = format!(
        "[^Alpha]: First definition.\n\nRead [^beta] then [^alpha].\n\n{}[^beta]: Second definition.\n\n[^ALPHA]: Duplicate.\n\nLast body.",
        "Before the notes.\n\n".repeat(25)
    );
    let mut ui = preview(&input, true);
    assert!(y(&ui, paragraph) < y(&ui, "Last body."));
    assert!(y(&ui, "Last body.") < y(&ui, "First definition."));
    assert!(y(&ui, "First definition.") < y(&ui, "Second definition."));
    assert!(ui.text_bounds("Duplicate.").is_none());

    let snapshot = ui.source.semantics();
    let reference = snapshot
        .node_by_role(SemanticRole::Link, "[2]", None)
        .unwrap();
    assert_eq!(
        reference.relations.as_ref().unwrap().description.as_deref(),
        Some("Footnote 2")
    );
    assert!(
        ui.source
            .handle_event(key("Tab", Modifiers::empty()))
            .handled
    );
    assert_eq!(ui.source.semantics().focus, Some(reference.id));
    assert!(
        ui.source
            .handle_event(key("Enter", Modifiers::empty()))
            .handled
    );
    ui.frame();
    assert!((0. ..200.).contains(&y(&ui, "Second definition.")));
    assert!(ui.source.take_effect().is_none());
}

#[test]
fn a_smaller_reference_uses_the_shaped_link_geometry() {
    let mut ui = preview(
        &format!(
            "Read [^id].\n\n{}[^id]: Jump here.",
            "Spacer.\n\n".repeat(25)
        ),
        true,
    );
    assert!(y(&ui, "Jump here.") > 200.);
    let block = &ui.view().0.document().blocks()[0];
    let span = &block.spans[0];
    assert_eq!(span.range, 5..8);
    assert_eq!(span.font_size_percent, Some(75));
    let snapshot = ui.source.semantics();
    let [left, top, right, bottom] = snapshot
        .node_by_role(SemanticRole::Link, "[1]", None)
        .unwrap()
        .bounds
        .map(f64::from);
    let position = Point {
        x: (left + right) * 0.5,
        y: (top + bottom) * 0.5,
    };
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        ui.source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
    }
    ui.frame();
    assert!((0. ..200.).contains(&y(&ui, "Jump here.")));
}

#[test]
fn a_late_definition_turns_an_unresolved_reference_into_a_link() {
    let mut ui = preview("A [^later] reference.", false);
    assert!(y(&ui, "A [^later] reference.") >= 0.);
    ui.source.update(|view| {
        view.0
            .push("\n\n| Ref |\n| --- |\n| [^later] |\n\n[^later]: Arrived.\n");
        view.0.finish();
    });
    ui.frame();
    assert!(y(&ui, "A [1] reference.") >= 0.);
    assert!(y(&ui, "[1]") >= 0.);
    let snapshot = ui.source.semantics();
    let references: Vec<_> = snapshot
        .nodes
        .iter()
        .filter(|node| node.role == SemanticRole::Link && node.label.as_deref() == Some("[1]"))
        .collect();
    assert_eq!(references.len(), 2);
    assert!(ui.source.handle_semantic_action(SemanticAction::Click {
        target: references[1].id
    }));
    ui.frame();
    assert!((0. ..200.).contains(&y(&ui, "Arrived.")));
    assert!(ui.source.take_effect().is_none());
}

#[test]
fn copies_follow_display_order_and_supply_referenced_definitions() {
    let input = "[^id]: Note body.\n\n[^id]\n\nAfter.";
    let mut ui = preview(input, true);
    let from = ui.text_caret("[1]", 0).unwrap();
    let to = ui.text_caret("[1]", 3).unwrap();
    for (phase, rect) in [
        (PointerPhase::Down, from),
        (PointerPhase::Move, to),
        (PointerPhase::Up, to),
    ] {
        ui.source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point {
                x: rect.x0 + 0.1,
                y: rect.center().y,
            },
            button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            buttons: u32::from(phase != PointerPhase::Up),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
    }
    let mods = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    let Some(ClipboardRequest::WriteContent(data)) =
        ui.source.handle_event(key("c", mods)).clipboard
    else {
        panic!("expected rich footnote selection");
    };
    assert_eq!(data.text.as_deref(), Some("[1]"));
    assert_eq!(data.formats["text/markdown"], b"[^id]\n\n[^id]: Note body.");
    assert!(
        data.html
            .as_deref()
            .unwrap()
            .contains("footnote-definition")
    );

    ui.source.handle_event(key("a", mods));
    let Some(ClipboardRequest::WriteContent(data)) =
        ui.source.handle_event(key("c", mods)).clipboard
    else {
        panic!("expected rich full-document selection");
    };
    assert_eq!(data.text.as_deref(), Some("[1]\n\nAfter.\n\nNote body."));
    assert_eq!(
        data.formats["text/markdown"],
        b"[^id]\n\nAfter.\n\n[^id]: Note body."
    );
}
