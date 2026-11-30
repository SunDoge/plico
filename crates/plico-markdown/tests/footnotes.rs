use plico::prelude::*;
use plico_markdown::{LinkHandlers, Stream};
use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerEvent, PointerPhase, SemanticAction, SemanticRole, TextContext, UiEvent,
    scene::layout_node_paragraph,
};
use plico_runtime::{HostView, Source};

struct Preview(Stream);
impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width_percent(100.)
            .height_percent(100.)
            .scroll_y(true)
            .children(|cx| {
                self.0.show_with_links(
                    cx,
                    LinkHandlers {
                        on_link: Some(&mut |_| {
                            panic!("a footnote must not reach the link callback")
                        }),
                        ..LinkHandlers::default()
                    },
                );
            });
    }
}

fn preview(markdown: &str, finish: bool) -> (Source<Preview>, TextContext) {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(markdown);
    if finish {
        stream.finish();
    }
    let mut source = Source::new(Preview(stream));
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.build_frame(&mut text, 440, 200);
    (source, text)
}

fn y(source: &Source<Preview>, label: &str) -> f32 {
    source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing {label:?}"))
        .rect[1]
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
    let (mut source, mut text) = preview(&input, true);
    assert!(y(&source, paragraph) < y(&source, "Last body."));
    assert!(y(&source, "Last body.") < y(&source, "First definition."));
    assert!(y(&source, "First definition.") < y(&source, "Second definition."));
    assert!(
        source
            .placed_nodes()
            .iter()
            .all(|node| node.paint.text.as_deref() != Some("Duplicate."))
    );

    let snapshot = source.semantic_snapshot().unwrap();
    let reference = snapshot
        .node_by_role(SemanticRole::Link, "[2]", None)
        .unwrap();
    assert_eq!(
        reference.relations.as_ref().unwrap().description.as_deref(),
        Some("Footnote 2")
    );
    assert!(source.handle_event(key("Tab", Modifiers::empty())).handled);
    assert_eq!(
        source.semantic_snapshot().unwrap().focus,
        Some(reference.id)
    );
    assert!(
        source
            .handle_event(key("Enter", Modifiers::empty()))
            .handled
    );
    source.build_frame(&mut text, 440, 200);
    assert!((0. ..200.).contains(&y(&source, "Second definition.")));
    assert!(source.take_effect().is_none());
}

#[test]
fn a_smaller_reference_uses_the_shaped_link_geometry() {
    let (mut source, mut text) = preview(
        &format!(
            "Read [^id].\n\n{}[^id]: Jump here.",
            "Spacer.\n\n".repeat(25)
        ),
        true,
    );
    assert!(y(&source, "Jump here.") > 200.);
    let node = source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some("Read [1]."))
        .unwrap();
    let run = &node.paint.text_runs[0];
    assert_eq!(run.range, 5..8);
    assert_eq!(run.font_size, node.paint.font_size * 0.75);
    let paragraph = layout_node_paragraph(&mut text, node).unwrap();
    let [left, top, right, bottom] = paragraph.selection_rects(run.range.clone())[0];
    let position = Point {
        x: f64::from(node.content_origin[0] + (left + right) * 0.5),
        y: f64::from(node.content_origin[1] + (top + bottom) * 0.5),
    };
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
    }
    source.build_frame(&mut text, 440, 200);
    assert!((0. ..200.).contains(&y(&source, "Jump here.")));
}

#[test]
fn a_late_definition_turns_an_unresolved_reference_into_a_link() {
    let (mut source, mut text) = preview("A [^later] reference.", false);
    assert!(y(&source, "A [^later] reference.") >= 0.);
    source.update(|view| {
        view.0
            .push("\n\n| Ref |\n| --- |\n| [^later] |\n\n[^later]: Arrived.\n");
        view.0.finish();
    });
    source.build_frame(&mut text, 440, 200);
    assert!(y(&source, "A [1] reference.") >= 0.);
    assert!(y(&source, "[1]") >= 0.);
    let snapshot = source.semantic_snapshot().unwrap();
    let references: Vec<_> = snapshot
        .nodes
        .iter()
        .filter(|node| node.role == SemanticRole::Link && node.label.as_deref() == Some("[1]"))
        .collect();
    assert_eq!(references.len(), 2);
    assert!(source.handle_semantic_action(SemanticAction::Click {
        target: references[1].id
    }));
    source.build_frame(&mut text, 440, 200);
    assert!((0. ..200.).contains(&y(&source, "Arrived.")));
    assert!(source.take_effect().is_none());
}

#[test]
fn copies_follow_display_order_and_supply_referenced_definitions() {
    let input = "[^id]: Note body.\n\n[^id]\n\nAfter.";
    let (mut source, mut text) = preview(input, true);
    let node = source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some("[1]"))
        .unwrap();
    let origin = node.content_origin;
    let paragraph = layout_node_paragraph(&mut text, node).unwrap();
    let from = paragraph.caret_rect(0).unwrap();
    let to = paragraph.caret_rect(3).unwrap();
    for (phase, rect) in [
        (PointerPhase::Down, from),
        (PointerPhase::Move, to),
        (PointerPhase::Up, to),
    ] {
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point {
                x: f64::from(origin[0] + rect[0]) + 0.1,
                y: f64::from(origin[1] + (rect[1] + rect[3]) * 0.5),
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
    let Some(ClipboardRequest::WriteContent(data)) = source.handle_event(key("c", mods)).clipboard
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

    source.handle_event(key("a", mods));
    let Some(ClipboardRequest::WriteContent(data)) = source.handle_event(key("c", mods)).clipboard
    else {
        panic!("expected rich full-document selection");
    };
    assert_eq!(data.text.as_deref(), Some("[1]\n\nAfter.\n\nNote body."));
    assert_eq!(
        data.formats["text/markdown"],
        b"[^id]\n\nAfter.\n\n[^id]: Note body."
    );
}
