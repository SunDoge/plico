//! Container arrow/Home/End traversal and Response focus reporting.
use plico::prelude::*;
use plico_renderer::{
    FrameSource, KeyEvent, KeyLocation, KeyPhase, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, SemanticAction, SemanticRole, TextContext, UiEvent, WindowMetrics,
};
use plico_runtime::{HostView, Source};

#[derive(Default)]
struct Demo {
    tab: usize,
    radio: usize,
    segment: usize,
    plain_focused: bool,
}

#[test]
fn themed_tabs_draw_only_the_selected_underline_on_the_bottom_edge() {
    let mut source = Source::new(Demo::default());
    source.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..Default::default()
    }));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 450, 240);
    let accent = source.theme().resolve(Color::Accent);
    let indicator = |source: &Source<Demo>, name, color: u32| {
        let tree = source.semantics();
        let tab = tree.node_by_role(SemanticRole::Tab, name, None).unwrap();
        let [left, _, right, bottom] = tab.bounds;
        let spacing = f32::from(source.theme().metrics.spacing);
        let rect = [
            left + spacing * 1.5,
            bottom - spacing * 0.5,
            right - spacing * 1.5,
            bottom,
        ];
        let underlines: Vec<_> = source
            .placed_nodes()
            .iter()
            .filter(|node| {
                node.paint.background.is_some_and(|paint| {
                    let rgba = paint.to_rgba8();
                    u32::from_be_bytes([0, rgba.r, rgba.g, rgba.b]) == color
                }) && node.rect[3] == bottom
                    && node.paint.opacity == 1.
            })
            .map(|node| node.rect)
            .collect();
        assert_eq!(
            underlines,
            [rect],
            "painted bounds: {:?}",
            source
                .placed_nodes()
                .iter()
                .filter_map(|node| node
                    .paint
                    .background
                    .map(|paint| (node.rect, paint.to_rgba8())))
                .collect::<Vec<_>>()
        );
        assert_eq!(tab.states.selected, Some(true));
        tab.id
    };
    let first = indicator(&source, "One", accent);
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: first }));
    source.handle_event(key("ArrowRight"));
    source.build_frame(&mut text, 450, 240);
    indicator(&source, "Two", accent);
    source.handle_event(UiEvent::Focus(false));
    source.build_frame(&mut text, 450, 240);
    indicator(&source, "Two", source.theme().muted);
}

#[test]
fn explicit_pointer_focus_hides_the_keyboard_ring_on_the_same_control() {
    #[derive(Default)]
    struct FocusDemo {
        request: Option<bool>,
        visible: bool,
    }
    impl HostView for FocusDemo {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            self.visible = button_base(cx, "Control")
                .children(|cx| {
                    if let Some(from_pointer) = self.request.take() {
                        if from_pointer {
                            cx.request_pointer_focus();
                        } else {
                            cx.request_focus();
                        }
                    }
                    text(cx, "Control");
                    cx.focus_visible()
                })
                .inner;
        }
    }
    let mut source = Source::new(FocusDemo::default());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 450, 240);
    let id = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Control", None)
        .unwrap()
        .id;
    for from_pointer in [false, true] {
        source.update(|view| view.request = Some(from_pointer));
        source.build_frame(&mut text, 450, 240);
        // The declaration reads the backend focus from the previous frame.
        source.build_frame(&mut text, 450, 240);
        assert_eq!(source.semantics().focus, Some(id));
        assert_eq!(source.view().visible, !from_pointer);
    }
}

#[test]
fn liquid_tabs_use_physical_drag_releases_in_both_inline_directions() {
    struct Glass {
        direction: Direction,
        selected: usize,
    }
    impl HostView for Glass {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).direction(self.direction).children(|cx| {
                plico::widgets::liquid::tabs(cx, &mut self.selected, &["A", "B", "C"], 56.);
                button(cx).text("Next");
            });
        }
    }
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut source = Source::new(Glass {
            direction,
            selected: 0,
        });
        source.handle_event(UiEvent::WindowMetrics(WindowMetrics {
            reduced_motion: true,
            reduced_transparency: true,
            ..Default::default()
        }));
        let mut text = TextContext::new();
        source.build_frame(&mut text, 450, 240);
        let center = |source: &Source<Glass>, name| {
            let tree = source.semantics();
            let tab = tree.node_by_role(SemanticRole::Tab, name, None).unwrap();
            let [left, top, right, bottom] = tab.bounds.map(f64::from);
            Point {
                x: (left + right) * 0.5,
                y: (top + bottom) * 0.5,
            }
        };
        let a = center(&source, "A");
        let c = center(&source, "C");
        assert_eq!(c.x > a.x, direction == Direction::Ltr);
        let pointer = |source: &mut Source<Glass>, phase, position, buttons| {
            source.handle_event(UiEvent::Pointer(PointerEvent {
                phase,
                position,
                button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                    .then_some(PointerButton::Primary),
                buttons,
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }));
        };
        pointer(&mut source, PointerPhase::Down, a, 1);
        source.build_frame(&mut text, 450, 240);
        pointer(&mut source, PointerPhase::Move, c, 1);
        source.build_frame(&mut text, 450, 240);
        pointer(&mut source, PointerPhase::Cancel, c, 0);
        source.build_frame(&mut text, 450, 240);
        assert_eq!(source.view().selected, 0);

        pointer(&mut source, PointerPhase::Down, a, 1);
        source.build_frame(&mut text, 450, 240);
        pointer(&mut source, PointerPhase::Move, c, 1);
        source.build_frame(&mut text, 450, 240);
        pointer(&mut source, PointerPhase::Up, c, 0);
        pointer(&mut source, PointerPhase::Move, a, 0);
        source.build_frame(&mut text, 450, 240);
        assert_eq!(source.view().selected, 2);
        let snapshot = source.semantics();
        let selected = snapshot.node_by_role(SemanticRole::Tab, "C", None).unwrap();
        assert_eq!(selected.states.selected, Some(true));
        assert_eq!(snapshot.focus, Some(selected.id));
        let selected_face = source
            .placed_nodes()
            .iter()
            .find(|node| node.rect == selected.bounds)
            .expect("selected tab face");
        assert_eq!(selected_face.paint.outline_width, 0.);
        assert!(source.placed_nodes().iter().any(|node| {
            let [left, top, right, bottom] = node.rect.map(f64::from);
            bottom - top == 2. && ((left + right) * 0.5 - c.x).abs() < 0.5
        }));
        source.handle_event(key("ArrowUp"));
        source.build_frame(&mut text, 450, 240);
        assert_eq!(source.view().selected, 1);
        assert!(focused_label(&source, SemanticRole::Tab, "B"));
        source.handle_event(key("Home"));
        source.build_frame(&mut text, 450, 240);
        assert_eq!(source.view().selected, 0);
        source.handle_event(key("Tab"));
        source.build_frame(&mut text, 450, 240);
        assert!(focused_label(&source, SemanticRole::Button, "Next"));
    }
}

impl HostView for Demo {
    fn show(&mut self, cx: &mut UiContext) {
        tabs(cx, &mut self.tab, &["One", "Two", "Three"]);
        radio_group_layout(cx)
            .aria_label("Greek letters")
            .children(|cx| {
                for (index, label) in ["Alpha", "Beta", "Gamma"].iter().enumerate() {
                    if radio(cx, label, self.radio == index).clicked() {
                        self.radio = index;
                    }
                }
            });
        segmented(cx, &mut self.segment, &["List", "Grid", "Columns"]);
        self.plain_focused = button(cx).text("Plain").response().focused();
    }
}

fn key(value: &str) -> UiEvent {
    UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: value.into(),
        code: value.into(),
        key_without_modifiers: value.into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers: Modifiers::empty(),
        repeat: false,
        synthetic: false,
    })
}

fn focus(source: &mut Source<Demo>, label: &str, role: SemanticRole, text: &mut TextContext) {
    let id = source
        .semantics()
        .node_by_role(role, label, None)
        .unwrap_or_else(|| panic!("{label:?} has role {role:?}"))
        .id;
    source.handle_semantic_action(SemanticAction::Focus { target: id });
    source.request_rebuild();
    source.build_frame(text, 720, 400);
}

fn focused_label(source: &Source<impl HostView>, role: SemanticRole, target: &str) -> bool {
    let semantics = source.semantics();
    semantics
        .node_by_role(role, target, None)
        .is_some_and(|node| semantics.focus == Some(node.id))
}

#[test]
fn plain_popover_traverses_both_directions_and_restores_preceding_focus() {
    #[derive(Default)]
    struct EditorTools {
        link: PopoverState,
    }

    impl HostView for EditorTools {
        fn show(&mut self, cx: &mut UiContext) {
            button(cx).text("Editor");
            popover(cx, &mut self.link, "Link")
                .keep_pointer_focus()
                .children(|cx| {
                    button(cx).text("Apply");
                    button(cx).text("Remove");
                });
        }
    }

    let mut source = Source::new(EditorTools::default());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 720, 400);
    source.handle_event(key("Tab"));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Button, "Editor"));

    source.update(|view| view.link.open());
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Button, "Apply"));
    source.handle_event(key("Tab"));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Button, "Remove"));
    source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Tab",
        Modifiers::SHIFT,
    )));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Button, "Apply"));

    source.handle_event(key("Escape"));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Button, "Editor"));
}

#[test]
fn tab_strip_and_radio_group_move_focus_with_arrows() {
    let mut source = Source::new(Demo::default());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 720, 400);
    focus(&mut source, "One", SemanticRole::Tab, &mut text);
    source.handle_event(key("ArrowRight"));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Tab, "Two"));
    source.handle_event(key("End"));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Tab, "Three"));
    source.handle_event(key("Home"));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Tab, "One"));

    assert!(
        source
            .semantics()
            .node_by_role(SemanticRole::RadioGroup, "Greek letters", None)
            .is_some()
    );
    focus(&mut source, "Alpha", SemanticRole::RadioButton, &mut text);
    source.handle_event(key("ArrowDown"));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::RadioButton, "Beta"));
}

#[test]
fn custom_tabs_use_one_stop_and_skip_disabled_tabs_in_rtl() {
    use plico_renderer::{Point, PointerButton, PointerEvent, PointerPhase};

    struct Custom {
        selected: usize,
        changes: usize,
    }
    impl HostView for Custom {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            button(cx).text("Before");
            if tabs_base(cx, &mut self.selected, 5)
                .list(|layout| layout.direction(Direction::Rtl).aria_label("Sections"))
                .children(|cx, tabs| {
                    for (index, name) in ["First", "General", "Locked", "Archive", "Last"]
                        .into_iter()
                        .enumerate()
                    {
                        let selected = tabs.selected() == index;
                        tabs.tab(cx, index, name)
                            .disabled(matches!(index, 0 | 2 | 4))
                            .style(|tab| {
                                tab.width(72.)
                                    .height(34.)
                                    .radius(8.)
                                    .background(if selected {
                                        Color::Accent
                                    } else {
                                        Color::Panel
                                    })
                            })
                            .children(|cx| {
                                text(cx, name);
                            });
                    }
                })
            {
                self.changes += 1;
            }
            button(cx).text("After");
        }
    }

    let mut source = Source::new(Custom {
        selected: 3,
        changes: 0,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 720, 400);
    let snapshot = source.semantics();
    assert!(
        snapshot
            .node_by_role(SemanticRole::TabList, "Sections", None)
            .is_some()
    );
    let locked = snapshot
        .node_by_role(SemanticRole::Tab, "Locked", None)
        .unwrap();
    assert!(locked.disabled);
    let [left, top, right, bottom] = locked.bounds;
    let position = Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from((top + bottom) * 0.5),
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
    source.build_frame(&mut text, 720, 400);
    assert_eq!(source.view().selected, 3);
    assert_eq!(source.view().changes, 0);

    for (input, role, focused, selected) in [
        ("Tab", SemanticRole::Button, "Before", 3),
        ("Tab", SemanticRole::Tab, "Archive", 3),
        ("ArrowRight", SemanticRole::Tab, "General", 1),
        ("ArrowUp", SemanticRole::Tab, "Archive", 3),
        ("Home", SemanticRole::Tab, "General", 1),
        ("End", SemanticRole::Tab, "Archive", 3),
        ("Tab", SemanticRole::Button, "After", 3),
    ] {
        source.handle_event(key(input));
        source.build_frame(&mut text, 720, 400);
        assert_eq!(source.view().selected, selected, "{input}");
        assert!(
            focused_label(&source, role, focused),
            "{input} should focus {focused}"
        );
    }
    assert_eq!(source.view().changes, 4);
    let snapshot = source.semantics();
    assert_eq!(
        snapshot
            .node_by_role(SemanticRole::Tab, "Archive", None)
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    assert_eq!(
        snapshot
            .node_by_role(SemanticRole::Tab, "General", None)
            .unwrap()
            .states
            .selected,
        Some(false)
    );
}

#[test]
fn response_reports_backend_focus() {
    let mut source = Source::new(Demo::default());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 720, 400);
    assert!(!source.view().plain_focused);
    focus(&mut source, "Plain", SemanticRole::Button, &mut text);
    assert!(source.view().plain_focused);
}

#[test]
fn segmented_control_selects_with_arrows_and_uses_one_tab_stop() {
    let mut source = Source::new(Demo::default());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 720, 400);
    focus(&mut source, "List", SemanticRole::RadioButton, &mut text);
    source.handle_event(key("ArrowRight"));
    source.build_frame(&mut text, 720, 400);
    assert_eq!(source.view().segment, 1);
    assert!(focused_label(&source, SemanticRole::RadioButton, "Grid"));
    source.handle_event(key("Tab"));
    source.build_frame(&mut text, 720, 400);
    assert!(focused_label(&source, SemanticRole::Button, "Plain"));
}

#[test]
fn semantic_click_activates_an_unselected_roving_tab() {
    let mut source = Source::new(Demo::default());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 720, 400);
    let target = source
        .semantics()
        .node_by_role(SemanticRole::Tab, "Two", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    source.build_frame(&mut text, 720, 400);
    assert_eq!(source.view().tab, 1);
}

#[test]
fn accessibility_reveals_an_offscreen_label_through_nested_ports_without_focusing_it() {
    struct Scroller;
    impl HostView for Scroller {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).height(120.).scroll_y(true).children(|cx| {
                button(cx).text("First").height(180.).shrink(0.);
                column(cx)
                    .height(100.)
                    .shrink(0.)
                    .scroll_y(true)
                    .children(|cx| {
                        text(cx, "Spacer").height(180.).shrink(0.);
                        text(cx, "Last").height(40.).shrink(0.);
                    });
            });
        }
    }
    let mut source = Source::new(Scroller);
    let mut text = TextContext::new();
    let mut scene = plico_renderer::Scene::new();
    source
        .render_frame(&mut scene, &mut text, (400, 300), 1.)
        .unwrap();
    let before = source.semantics();
    let first = before
        .node_by_role(SemanticRole::Button, "First", None)
        .unwrap()
        .id;
    let last = before
        .node_by_role(SemanticRole::Label, "Last", None)
        .unwrap();
    assert!(last.bounds[1] >= 120.);
    let target = last.id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target: first }));
    source
        .render_frame(&mut scene, &mut text, (400, 300), 1.)
        .unwrap();
    for _ in 0..2 {
        assert!(source.handle_semantic_action(SemanticAction::ScrollIntoView { target }));
        source
            .render_frame(&mut scene, &mut text, (400, 300), 1.)
            .unwrap();
        let snapshot = source.semantics();
        let last = snapshot
            .node_by_role(SemanticRole::Label, "Last", None)
            .unwrap();
        assert_eq!([last.bounds[1], last.bounds[3]], [80., 120.]);
        assert_eq!(snapshot.focus, Some(first));
    }
    for _ in 0..2 {
        assert!(source.handle_semantic_action(SemanticAction::ScrollIntoView { target: first }));
        source
            .render_frame(&mut scene, &mut text, (400, 300), 1.)
            .unwrap();
        assert_eq!(
            source
                .semantics()
                .node_by_role(SemanticRole::Button, "First", None)
                .unwrap()
                .bounds[1],
            0.
        );
    }
}

#[derive(Default)]
struct SplitActions {
    menu: PopoverState,
    saves: usize,
    copies: usize,
    block_save: bool,
    block_group: bool,
}

impl HostView for SplitActions {
    fn show(&mut self, cx: &mut UiContext) {
        button(cx).text("Before");
        let result = primary_split_button(cx, &mut self.menu, "Save")
            .action_disabled(self.block_save)
            .disabled(self.block_group)
            .children(|cx| {
                if menu_item(cx, "Save a copy").clicked() {
                    self.copies += 1;
                }
            });
        self.saves += usize::from(result.action.clicked());
        button(cx).text("After");
    }
}

#[test]
fn split_button_roves_and_opens_menu_independently() {
    use plico_renderer::SemanticPopup;

    let mut source = Source::new(SplitActions::default());
    let mut tcx = TextContext::new();
    source.build_frame(&mut tcx, 720, 400);
    let focus_is = |source: &Source<SplitActions>, label, role| {
        let tree = source.semantics();
        tree.node_by_role(role, label, None)
            .is_some_and(|node| tree.focus == Some(node.id))
    };
    let send = |source: &mut Source<SplitActions>, tcx: &mut TextContext, key| {
        source.handle_event(key);
        source.build_frame(tcx, 720, 400);
    };
    let semantics = source.semantics();
    let group = semantics
        .node_by_role(SemanticRole::Group, "Save", None)
        .unwrap();
    assert_eq!(group.children.len(), 2);
    let trigger = semantics
        .node_by_role(SemanticRole::Button, "More options", None)
        .unwrap();
    assert_eq!(trigger.states.popup, Some(SemanticPopup::Menu));

    send(&mut source, &mut tcx, key("Tab"));
    assert!(focus_is(&source, "Before", SemanticRole::Button));
    send(&mut source, &mut tcx, key("Tab"));
    assert!(focus_is(&source, "Save", SemanticRole::Button));
    send(&mut source, &mut tcx, key("Enter"));
    assert_eq!(source.view().saves, 1);
    send(&mut source, &mut tcx, key("ArrowRight"));
    assert!(focus_is(&source, "More options", SemanticRole::Button));
    send(&mut source, &mut tcx, key("Tab"));
    assert!(focus_is(&source, "After", SemanticRole::Button));
    let UiEvent::Key(mut back) = key("Tab") else {
        unreachable!()
    };
    back.modifiers = Modifiers::SHIFT;
    send(&mut source, &mut tcx, UiEvent::Key(back));
    assert!(focus_is(&source, "More options", SemanticRole::Button));

    send(&mut source, &mut tcx, key("ArrowLeft"));
    assert!(focus_is(&source, "Save", SemanticRole::Button));
    let UiEvent::Key(mut open) = key("ArrowDown") else {
        unreachable!()
    };
    open.modifiers = Modifiers::ALT;
    send(&mut source, &mut tcx, UiEvent::Key(open));
    assert!(source.view().menu.is_open());
    assert!(focus_is(&source, "Save a copy", SemanticRole::MenuItem));
    send(&mut source, &mut tcx, key("Enter"));
    assert_eq!(source.view().copies, 1);
    assert_eq!(source.view().saves, 1);
    assert!(!source.view().menu.is_open());

    source.update(|view| view.block_save = true);
    source.build_frame(&mut tcx, 720, 400);
    let semantics = source.semantics();
    let action = semantics
        .node_by_role(SemanticRole::Button, "Save", None)
        .unwrap();
    assert!(action.disabled);
    let trigger = semantics
        .node_by_role(SemanticRole::Button, "More options", None)
        .unwrap();
    assert!(!trigger.disabled);
    assert!(source.handle_semantic_action(SemanticAction::Click { target: trigger.id }));
    source.build_frame(&mut tcx, 720, 400);
    assert!(source.view().menu.is_open());
    source.update(|view| view.block_group = true);
    source.build_frame(&mut tcx, 720, 400);
    assert!(!source.view().menu.is_open());
}
