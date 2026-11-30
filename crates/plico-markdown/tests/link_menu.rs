use plico::{ContextMenuItem, prelude::*};
use plico_markdown::{LinkHandlers, Stream};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
    PointerProperties, TextContext, UiEvent,
    platform::{EffectCompletion, EffectPayload, EffectRequest, EffectResult},
    scene::layout_node_paragraph,
};
use plico_runtime::{HostView, Source};
use std::sync::Arc;

const FILE: &str = "file:///proj/notes.md";
const WEB: &str = "https://example.org/";
const MARKDOWN: &str = concat!(
    "Intro text.\n\n[Notes](file:///proj/notes.md)\n\n[Top](#heading)\n\n",
    "| [Website](https://example.org/) |\n| --- |\n\n",
    "# Heading\n\n[Incomplete](https://example.org",
);

struct Preview {
    stream: Stream,
    commands: Vec<(String, String)>,
    outer_menu: bool,
}

fn item(id: &str, label: &str, enabled: bool) -> ContextMenuItem {
    ContextMenuItem::Item {
        id: id.into(),
        label: label.into(),
        enabled,
        checked: false,
    }
}

impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).width_percent(100.).children(|cx| {
            if self.outer_menu {
                cx.context_menu(|| vec![item("quote", "Quote", true)]);
            }
            self.stream.show_with_links(
                cx,
                LinkHandlers {
                    menu: Some(Arc::new(|destination| {
                        vec![
                            item("copy", &format!("Copy address of {destination}"), true),
                            ContextMenuItem::Submenu {
                                label: "Actions".into(),
                                items: vec![
                                    item("inspect", "Inspect link", true),
                                    item("disabled", "Disabled", false),
                                ],
                            },
                        ]
                    })),
                    on_menu_command: Some(&mut |destination, command| {
                        self.commands.push((destination.into(), command.into()));
                    }),
                    ..LinkHandlers::default()
                },
            );
        });
    }
}

fn preview(outer_menu: bool) -> (Source<Preview>, TextContext) {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(MARKDOWN);
    let mut source = Source::new(Preview {
        stream,
        commands: Vec::new(),
        outer_menu,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 500, 350);
    (source, text)
}

fn caret(source: &Source<Preview>, text: &mut TextContext, label: &str, byte: usize) -> Point {
    let node = source
        .placed_nodes()
        .iter()
        .find(|node| {
            node.paint
                .text
                .as_deref()
                .is_some_and(|text| text.starts_with(label))
        })
        .unwrap();
    let rect = layout_node_paragraph(text, node)
        .unwrap()
        .caret_rect(byte)
        .unwrap();
    Point {
        x: f64::from(node.content_origin[0] + rect[0]) + 0.1,
        y: f64::from(node.content_origin[1] + (rect[1] + rect[3]) / 2.),
    }
}

fn pointer(
    source: &mut Source<Preview>,
    phase: PointerPhase,
    button: PointerButton,
    position: Point,
) {
    source.handle_event(UiEvent::Pointer(PointerEvent {
        phase,
        position,
        button: (phase != PointerPhase::Move).then_some(button),
        buttons: match (phase, button) {
            (PointerPhase::Up, _) => 0,
            (_, PointerButton::Secondary) => 2,
            _ => 1,
        },
        modifiers: Modifiers::empty(),
        properties: PointerProperties::default(),
    }));
}

fn menu(
    source: &mut Source<Preview>,
    text: &mut TextContext,
    label: &str,
    byte: usize,
) -> EffectRequest {
    let point = caret(source, text, label, byte);
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        pointer(source, phase, PointerButton::Secondary, point);
    }
    source.build_frame(text, 500, 350);
    source.take_effect().expect("expected context menu")
}

fn items(request: &EffectRequest) -> &[ContextMenuItem] {
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected menu, got {:?}", request.payload);
    };
    &menu.items
}

fn complete(source: &mut Source<Preview>, request: EffectRequest, command: Option<&str>) {
    source.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(command.map(str::to_owned)),
    });
}

#[test]
fn link_menu_beats_ancestor_menu_and_routes_custom_submenu_commands() {
    let (mut source, mut text) = preview(true);
    let request = menu(&mut source, &mut text, "Notes", 2);
    let menu_items = items(&request);
    assert_eq!(
        menu_items[0],
        item("link-0", &format!("Copy address of {FILE}"), true)
    );
    let ContextMenuItem::Submenu { items: submenu, .. } = &menu_items[1] else {
        panic!("missing Actions submenu");
    };
    assert_eq!(submenu[0], item("link-1", "Inspect link", true));
    assert_eq!(menu_items[2], ContextMenuItem::Separator);
    assert_eq!(menu_items[3], item("copy", "Copy", false));
    complete(&mut source, request, Some("link-1"));
    source.build_frame(&mut text, 500, 350);
    assert_eq!(source.view().commands, [(FILE.into(), "inspect".into())]);
    assert!(source.take_effect().is_none());

    for label in ["Intro text", "Top", "[Incomplete]"] {
        let request = menu(&mut source, &mut text, label, 2);
        assert_eq!(items(&request), &[item("quote", "Quote", true)], "{label}");
        complete(&mut source, request, None);
    }
}

#[test]
fn link_menu_preserves_selection_and_edit_commands_cannot_collide_with_custom_ids() {
    let (mut source, mut text) = preview(false);
    let start = caret(&source, &mut text, "Notes", 0);
    let end = caret(&source, &mut text, "Notes", 5);
    for (phase, at) in [
        (PointerPhase::Down, start),
        (PointerPhase::Move, end),
        (PointerPhase::Up, end),
    ] {
        pointer(&mut source, phase, PointerButton::Primary, at);
    }
    assert_eq!(source.selected_text().as_deref(), Some("Notes"));
    let request = menu(&mut source, &mut text, "Notes", 2);
    assert_eq!(items(&request)[3], item("copy", "Copy", true));
    complete(&mut source, request, Some("copy"));
    let effect = source.take_effect().unwrap();
    let EffectPayload::ClipboardWriteContent(content) = effect.payload else {
        panic!("expected selection clipboard content");
    };
    assert_eq!(content.text.as_deref(), Some("Notes"));
    assert!(source.view().commands.is_empty());

    let request = menu(&mut source, &mut text, "Notes", 2);
    complete(&mut source, request, Some("link-0"));
    source.build_frame(&mut text, 500, 350);
    assert_eq!(source.view().commands, [(FILE.into(), "copy".into())]);
}

#[test]
fn shift_f10_opens_focused_table_link_and_replaced_links_reject_stale_commands() {
    let (mut source, mut text) = preview(false);
    source.set_semantics_enabled(true);
    let snapshot = source.semantic_snapshot().unwrap();
    assert!(
        snapshot
            .node_by_role(plico_renderer::SemanticRole::Link, "Notes", None)
            .is_none()
    );
    let target = snapshot
        .node_by_role(plico_renderer::SemanticRole::Link, "Website", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(plico_renderer::SemanticAction::Focus { target }));
    source.build_frame(&mut text, 500, 350);
    assert!(
        source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "F10",
                Modifiers::SHIFT
            )))
            .handled
    );
    let request = source.take_effect().unwrap();
    assert_eq!(
        items(&request)[0],
        item("link-0", &format!("Copy address of {WEB}"), true)
    );
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        unreachable!()
    };
    assert!(menu.keyboard_focus.is_some());

    source.update(|view| {
        view.stream = Stream::default();
        view.stream.reduced_motion = true;
        view.stream
            .push(&MARKDOWN.replace(WEB, "https://new.example.org/"));
    });
    source.build_frame(&mut text, 500, 350);
    complete(&mut source, request, Some("link-0"));
    source.build_frame(&mut text, 500, 350);
    assert!(source.view().commands.is_empty());
}
