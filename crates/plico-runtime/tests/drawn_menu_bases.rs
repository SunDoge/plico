//! MyGO ui/popovermenu.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.
use plico::Style;
use plico::prelude::*;
use plico_renderer::{SemanticNode, SemanticRole, SemanticToggleState};
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Demo {
    menu: PopoverState,
    nested: PopoverState,
    checked: bool,
    context: ContextMenuState,
    context_actions: usize,
    actions: usize,
    outside: usize,
    near_right: bool,
    rtl: bool,
}

impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .align(if self.near_right {
                Align::End
            } else {
                Align::Start
            })
            .padding(16.)
            .gap(8.)
            .direction(if self.rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            })
            .children(|cx| {
                menu_base(cx, &mut self.menu, "Commands")
                    .trigger_style(Style {
                        width: Some(120.),
                        padding: 5.,
                        ..Default::default()
                    })
                    .panel_style(Style {
                        width: Some(144.),
                        padding: 6.,
                        scroll_y: true,
                        ..Default::default()
                    })
                    .children(
                        |cx, expanded| {
                            text(
                                cx,
                                if expanded {
                                    "Commands open"
                                } else {
                                    "Show commands"
                                },
                            );
                        },
                        |cx| {
                            submenu_base(cx, &mut self.nested, "More")
                                .trigger_style(Style {
                                    width_percent: Some(100.),
                                    height: Some(30.),
                                    ..Default::default()
                                })
                                .panel_style(Style {
                                    width: Some(110.),
                                    padding: 6.,
                                    scroll_y: true,
                                    ..Default::default()
                                })
                                .children(
                                    |cx, _| {
                                        text(cx, "More actions");
                                    },
                                    |cx| {
                                        menu_item(cx, "Unavailable").disabled(true);
                                        if menu_item(cx, "Duplicate")
                                            .face(|item, highlighted| {
                                                item.padding(4.).children(|cx| {
                                                    text(
                                                        cx,
                                                        if highlighted {
                                                            "Duplicate focused"
                                                        } else {
                                                            "Duplicate"
                                                        },
                                                    );
                                                })
                                            })
                                            .response
                                            .clicked()
                                        {
                                            self.actions += 1;
                                        }
                                    },
                                );
                            menu_group(cx, "Density").children(|cx| {
                                if menu_item(cx, "Compact")
                                    .radio(self.checked)
                                    .keep_open()
                                    .clicked()
                                {
                                    self.checked = !self.checked;
                                    cx.request_rebuild();
                                }
                                menu_item(cx, "Large").radio(!self.checked);
                            });
                            menu_item(cx, "Copy");
                            menu_item(cx, "Cut");
                        },
                    );
                if button(cx).text("After").clicked() {
                    self.outside += 1;
                }
                let target = cx.popover_anchor("context-target");
                column(cx).context_menu_anchor(target).children(|cx| {
                    button(cx).text("Context target").width(180.);
                });
                context_menu_base(cx, target, &mut self.context, "Context actions")
                    .panel_style(Style {
                        width: Some(160.),
                        padding: 6.,
                        ..Default::default()
                    })
                    .children(|cx| {
                        menu_item(cx, "Unavailable action").disabled(true);
                        if menu_item(cx, "Copy target").clicked() {
                            self.context_actions += 1;
                        }
                    });
            });
    }
}

fn center(node: &SemanticNode) -> (f64, f64) {
    let [left, top, right, bottom] = node.bounds;
    (f64::from(left + right) * 0.5, f64::from(top + bottom) * 0.5)
}

fn assert_menu_focus(ui: &Tester<Demo>, name: &str, item: u64) {
    let panel = ui.get_by_role(SemanticRole::Menu, name).unwrap();
    assert_eq!(ui.snapshot().focus, Some(panel.id));
    assert_eq!(panel.active_descendant, Some(item));
}

#[test]
fn keyboard_opens_submenu_and_restores_each_focus_level() {
    let mut ui = Tester::new(Demo::default(), 500, 340).unwrap();
    ui.key("Tab").unwrap();
    ui.key("ArrowDown").unwrap();
    let more = ui.get_by_role(SemanticRole::MenuItem, "More").unwrap();
    assert_menu_focus(&ui, "Commands", more.id);
    ui.key("ArrowRight").unwrap();
    let child = ui.get_by_role(SemanticRole::Menu, "More").unwrap();
    assert!(child.bounds[0] >= more.bounds[2]);
    assert_eq!(child.bounds[1], more.bounds[1]);
    let duplicate = ui.get_by_role(SemanticRole::MenuItem, "Duplicate").unwrap();
    assert_menu_focus(&ui, "More", duplicate.id);
    assert_eq!(
        (duplicate.states.set_position, duplicate.states.set_size),
        (Some(2), Some(2))
    );
    ui.key("Escape").unwrap();
    assert!(ui.view().menu.is_open());
    assert!(!ui.view().nested.is_open());
    assert_menu_focus(&ui, "Commands", more.id);

    ui.key("ArrowRight").unwrap();
    ui.key("ArrowLeft").unwrap();
    assert!(!ui.view().nested.is_open());
    ui.key("ArrowRight").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().actions, 1);
    assert!(!ui.view().nested.is_open());
    assert!(!ui.view().menu.is_open());
    assert_eq!(ui.snapshot().focus, Some(ui.find("Commands").unwrap().id));

    ui.key("ArrowDown").unwrap();
    ui.key("ArrowRight").unwrap();
    ui.key("Tab").unwrap();
    assert!(!ui.view().menu.is_open());
    assert_eq!(ui.snapshot().focus, Some(ui.find("After").unwrap().id));
}

#[test]
fn trigger_uses_pointer_down_and_radio_can_keep_the_menu_open() {
    let mut ui = Tester::new(Demo::default(), 500, 340).unwrap();
    let (x, y) = center(&ui.find("Commands").unwrap());
    ui.press_at(x, y).unwrap();
    assert!(ui.view().menu.is_open());
    ui.release_at(x, y).unwrap();
    ui.click("Compact").unwrap();
    assert!(ui.view().checked && ui.view().menu.is_open());
    assert_eq!(
        ui.get_by_role(SemanticRole::MenuItemRadio, "Compact")
            .unwrap()
            .states
            .checked,
        Some(SemanticToggleState::On)
    );
    ui.press_at(475., 270.).unwrap();
    assert!(!ui.view().menu.is_open());
    ui.release_at(475., 270.).unwrap();
    assert_eq!(ui.view().outside, 0);
}

#[test]
fn pointer_opens_submenu_and_layout_flips_near_the_window_edge() {
    let mut ui = Tester::new(
        Demo {
            near_right: true,
            ..Default::default()
        },
        500,
        340,
    )
    .unwrap();
    ui.click("Commands").unwrap();
    let more = ui.get_by_role(SemanticRole::MenuItem, "More").unwrap();
    let (x, y) = center(&more);
    ui.move_pointer(x, y).unwrap();
    let child = ui.get_by_role(SemanticRole::Menu, "More").unwrap();
    assert!(child.bounds[2] <= more.bounds[0]);
    assert_eq!(child.bounds[1], more.bounds[1]);
    let (x, y) = center(
        &ui.get_by_role(SemanticRole::MenuItemRadio, "Compact")
            .unwrap(),
    );
    ui.move_pointer(x, y).unwrap();
    assert!(!ui.view().nested.is_open());
    assert!(ui.view().menu.is_open());
}

#[test]
fn rtl_reverses_the_keyboard_direction() {
    let mut ui = Tester::new(
        Demo {
            rtl: true,
            near_right: true,
            ..Default::default()
        },
        500,
        340,
    )
    .unwrap();
    ui.key("Tab").unwrap();
    ui.key("ArrowDown").unwrap();
    ui.key("ArrowLeft").unwrap();
    assert!(ui.view().nested.is_open());
    ui.key("ArrowRight").unwrap();
    assert!(!ui.view().nested.is_open());
}

#[test]
fn pointer_heading_for_submenu_defers_switching_rows_for_300_ms() {
    let mut ui = Tester::new(Demo::default(), 500, 340).unwrap();
    ui.click("Commands").unwrap();
    let more = ui.get_by_role(SemanticRole::MenuItem, "More").unwrap();
    let start = (
        f64::from(more.bounds[0]) + 6.,
        f64::from(more.bounds[3]) - 3.,
    );
    ui.move_pointer(start.0, start.1).unwrap();
    let child = ui.get_by_role(SemanticRole::Menu, "More").unwrap();
    let compact = ui
        .get_by_role(SemanticRole::MenuItemRadio, "Compact")
        .unwrap();
    let crossing = (
        (start.0 + f64::from(child.bounds[0])) * 0.5,
        f64::from(compact.bounds[1]) + 6.,
    );
    ui.move_pointer(crossing.0, crossing.1).unwrap();
    assert!(ui.view().nested.is_open());
    ui.advance(std::time::Duration::from_millis(299)).unwrap();
    assert!(ui.view().nested.is_open());
    ui.advance(std::time::Duration::from_millis(2)).unwrap();
    assert!(!ui.view().nested.is_open());
    assert!(ui.view().menu.is_open());
    assert_menu_focus(&ui, "Commands", compact.id);
}

#[test]
fn group_navigation_chooses_the_checked_item_and_typeahead_uses_a_prefix() {
    let mut ui = Tester::new(Demo::default(), 500, 340).unwrap();
    ui.key("Tab").unwrap();
    ui.key("ArrowDown").unwrap();
    ui.key("ArrowDown").unwrap();
    let focus_is =
        |ui: &Tester<Demo>, name| assert_menu_focus(ui, "Commands", ui.find(name).unwrap().id);
    let compact = ui.find("Compact").unwrap();
    let large = ui.find("Large").unwrap();
    let panel = ui.get_by_role(SemanticRole::Menu, "Commands").unwrap();
    assert_eq!(compact.bounds[1], large.bounds[1]);
    assert!(compact.bounds[2] <= large.bounds[0]);
    assert!(large.bounds[2] <= panel.bounds[2]);
    assert_eq!(
        (compact.states.set_position, compact.states.set_size),
        (Some(1), Some(2))
    );
    focus_is(&ui, "Large");
    ui.key("ArrowRight").unwrap();
    focus_is(&ui, "Compact");
    ui.key("ArrowDown").unwrap();
    focus_is(&ui, "Copy");
    ui.key("c").unwrap();
    focus_is(&ui, "Cut");
    ui.key("o").unwrap();
    focus_is(&ui, "Compact");
}

#[test]
fn drawn_context_menu_supports_pointer_and_keyboard_opening() {
    use plico_renderer::{
        Point, PointerButton, PointerEvent, PointerPhase, PointerProperties, UiEvent,
    };

    let mut ui = Tester::new(Demo::default(), 500, 340).unwrap();
    let target = ui.find("Context target").unwrap();
    let [left, top, _, bottom] = target.bounds;
    let (x, y) = (f64::from(left) + 18., f64::from(top + bottom) * 0.5);
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        ui.dispatch_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x, y },
            button: Some(PointerButton::Secondary),
            buttons: if phase == PointerPhase::Down { 2 } else { 0 },
            modifiers: Modifiers::empty(),
            properties: PointerProperties::default(),
        }))
        .unwrap();
    }
    let menu = ui
        .get_by_role(SemanticRole::Menu, "Context actions")
        .unwrap();
    assert_eq!([menu.bounds[0], menu.bounds[1]], [x as f32, y as f32]);
    ui.click("Copy target").unwrap();
    assert_eq!(ui.view().context_actions, 1);
    assert!(!ui.view().context.is_open());

    ui.click("Context target").unwrap();
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "F10",
        Modifiers::SHIFT,
    )))
    .unwrap();
    let menu = ui
        .get_by_role(SemanticRole::Menu, "Context actions")
        .unwrap();
    assert_eq!(menu.bounds[0], left);
    assert_eq!(menu.bounds[1], bottom);
    assert_menu_focus(&ui, "Context actions", ui.find("Copy target").unwrap().id);
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().context_actions, 2);
    assert_eq!(ui.snapshot().focus, Some(target.id));
}
