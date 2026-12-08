use plico::ContextMenuItem;
use plico_markdown::{LinkHandlers, Stream, ViewOptions};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
    PointerProperties, SemanticRole, UiEvent,
    platform::{EffectCompletion, EffectPayload, EffectRequest, EffectResult},
};
use plico_tree::{Size, TreeTester, prelude::*};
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

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let mut show_markdown = |ui: &mut Ui<'_>| {
            self.stream.show_with_options(
                ui,
                ViewOptions {
                    links: LinkHandlers {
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
                    on_open_url: Some(&mut |_| panic!("expected menu rather than link activation")),
                    ..ViewOptions::default()
                },
            );
        };
        if self.outer_menu {
            context_menu("Fallback").focusable(false).show(
                ui,
                column().width_full(),
                &[MenuItem::new("quote", "Quote")],
                show_markdown,
            );
        } else {
            show_markdown(ui);
        }
    }
}

fn preview(outer_menu: bool) -> TreeTester<Preview> {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(MARKDOWN);
    TreeTester::with_viewport(
        Preview {
            stream,
            commands: Vec::new(),
            outer_menu,
        },
        Size::new(500., 350.),
    )
}

fn caret(ui: &mut TreeTester<Preview>, label: &str, byte: usize) -> Point {
    let snapshot = ui.source.semantics();
    let shown = snapshot
        .nodes
        .iter()
        .filter_map(|node| node.label.as_deref())
        .find(|shown| shown.starts_with(label))
        .unwrap();
    let rect = ui.text_caret(shown, byte).unwrap();
    Point {
        x: rect.x0 + 0.1,
        y: rect.center().y,
    }
}

fn pointer(
    source: &mut TreeSource<Preview>,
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

fn right_click(ui: &mut TreeTester<Preview>, label: &str, byte: usize) {
    let point = caret(ui, label, byte);
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        pointer(&mut ui.source, phase, PointerButton::Secondary, point);
    }
    ui.frame();
}

fn menu(ui: &mut TreeTester<Preview>, label: &str, byte: usize) -> EffectRequest {
    right_click(ui, label, byte);
    ui.source.take_effect().expect("expected context menu")
}

fn items(request: &EffectRequest) -> &[ContextMenuItem] {
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected menu, got {:?}", request.payload);
    };
    &menu.items
}

fn complete(source: &mut TreeSource<Preview>, request: EffectRequest, command: Option<&str>) {
    source.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(command.map(str::to_owned)),
    });
}

#[test]
fn link_menu_beats_ancestor_menu_and_routes_custom_submenu_commands() {
    let mut ui = preview(true);
    let request = menu(&mut ui, "Notes", 2);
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
    complete(&mut ui.source, request, Some("link-1"));
    ui.frame();
    assert_eq!(ui.view().commands, [(FILE.into(), "inspect".into())]);
    assert!(ui.source.take_effect().is_none());

    for label in ["Intro text", "Top", "[Incomplete]"] {
        right_click(&mut ui, label, 2);
        assert!(ui.source.take_effect().is_none(), "{label}");
        assert!(
            ui.semantics()
                .node_by_role(SemanticRole::MenuItem, "Quote", None)
                .is_some(),
            "fallback menu for {label}",
        );
        ui.press_key("Escape");
        assert!(ui.settle_for(30, std::time::Duration::from_millis(16)));
    }
}

#[test]
fn link_menu_preserves_selection_and_edit_commands_cannot_collide_with_custom_ids() {
    let mut ui = preview(false);
    let start = caret(&mut ui, "Notes", 0);
    let end = caret(&mut ui, "Notes", 5);
    for (phase, at) in [
        (PointerPhase::Down, start),
        (PointerPhase::Move, end),
        (PointerPhase::Up, end),
    ] {
        pointer(&mut ui.source, phase, PointerButton::Primary, at);
    }
    assert_eq!(ui.source.selected_text().as_deref(), Some("Notes"));
    let request = menu(&mut ui, "Notes", 2);
    assert_eq!(items(&request)[3], item("copy", "Copy", true));
    complete(&mut ui.source, request, Some("copy"));
    let effect = ui.source.take_effect().unwrap();
    let EffectPayload::ClipboardWriteContent(content) = effect.payload else {
        panic!("expected selection clipboard content");
    };
    assert_eq!(content.text.as_deref(), Some("Notes"));
    assert!(ui.view().commands.is_empty());

    let request = menu(&mut ui, "Notes", 2);
    complete(&mut ui.source, request, Some("link-0"));
    ui.frame();
    assert_eq!(ui.view().commands, [(FILE.into(), "copy".into())]);
}

#[test]
fn shift_f10_opens_focused_table_link_and_replaced_links_reject_stale_commands() {
    let mut ui = preview(false);
    let snapshot = ui.source.semantics();
    assert!(
        snapshot
            .node_by_role(plico_renderer::SemanticRole::Link, "Notes", None)
            .is_none()
    );
    let target = snapshot
        .node_by_role(plico_renderer::SemanticRole::Link, "Website", None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(plico_renderer::SemanticAction::Focus { target })
    );
    ui.frame();
    assert!(
        ui.source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "F10",
                Modifiers::SHIFT
            )))
            .handled
    );
    let request = ui.source.take_effect().unwrap();
    assert_eq!(
        items(&request)[0],
        item("link-0", &format!("Copy address of {WEB}"), true)
    );
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        unreachable!()
    };
    assert!(menu.keyboard_focus.is_some());

    ui.source.update(|view| {
        view.stream = Stream::default();
        view.stream.reduced_motion = true;
        view.stream
            .push(&MARKDOWN.replace(WEB, "https://new.example.org/"));
    });
    ui.frame();
    complete(&mut ui.source, request, Some("link-0"));
    ui.frame();
    assert!(ui.view().commands.is_empty());
}
