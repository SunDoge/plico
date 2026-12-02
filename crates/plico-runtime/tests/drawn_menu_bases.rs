//! MyGO ui/popovermenu.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.
use plico::Style;
use plico::prelude::*;
use plico_renderer::{SemanticNode, SemanticRole, SemanticToggleState};
use plico_runtime::{HostView, testing::Tester};

const RENAME: Shortcut = Shortcut::primary("r").shift();

#[derive(Default)]
struct AnnotatedMenu {
    menu: PopoverState,
    annotated: bool,
    rtl: bool,
    renames: usize,
}

impl HostView for AnnotatedMenu {
    fn on_unhandled_key(&mut self, key: &KeyEvent) -> bool {
        if RENAME.matches(key) {
            self.renames += 1;
            return true;
        }
        false
    }

    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).padding(32.).children(|cx| {
            menu(cx, &mut self.menu, "File")
                .direction(if self.rtl {
                    Direction::Rtl
                } else {
                    Direction::Ltr
                })
                .width(245.)
                .children(|cx| {
                    let rename = menu_item(cx, "Rename document");
                    let rename = if self.annotated {
                        rename
                            .subtitle("Change the displayed file name")
                            .trailing("Draft")
                            .shortcut(RENAME)
                            .tooltip("Keeps the extension")
                    } else {
                        rename
                    };
                    if rename.clicked() {
                        self.renames += 1;
                    }
                    menu_item(cx, "Downloads")
                        .trailing("40%")
                        .radio(true)
                        .content(|cx, state| {
                            text(cx, "Downloading").color(state.color);
                        });
                });
        });
    }
}

#[test]
fn menu_annotations_keep_label_shortcut_and_help_independent() {
    let mut ui = Tester::new(
        AnnotatedMenu {
            annotated: true,
            ..Default::default()
        },
        500,
        320,
    )
    .unwrap();
    let key = KeyEvent::logical(
        KeyPhase::Down,
        "r",
        if cfg!(target_os = "macos") {
            Modifiers::META | Modifiers::SHIFT
        } else {
            Modifiers::CONTROL | Modifiers::SHIFT
        },
    );
    ui.dispatch_event(plico_renderer::UiEvent::Key(key))
        .unwrap();
    assert_eq!(ui.view().renames, 1);
    ui.click("File").unwrap();
    ui.settle().unwrap();
    let entry = ui
        .get_by_role(SemanticRole::MenuItem, "Rename document")
        .unwrap();
    let details = entry.relations.unwrap();
    assert_eq!(
        details.keyboard_shortcut.as_deref(),
        Some(RENAME.label().as_str())
    );
    assert_eq!(
        details.description.as_deref(),
        Some("Change the displayed file name\nDraft\nKeeps the extension")
    );
    let custom = ui
        .get_by_role(SemanticRole::MenuItemRadio, "Downloads")
        .unwrap();
    assert_eq!(custom.states.checked, Some(SemanticToggleState::On));
    assert_eq!(
        custom.relations.unwrap().description.as_deref(),
        Some("40%")
    );

    ui.update_view(|view| view.annotated = false).unwrap();
    let entry = ui
        .get_by_role(SemanticRole::MenuItem, "Rename document")
        .unwrap();
    assert!(entry.relations.is_none());
    ui.click("Rename document").unwrap();
    assert_eq!(ui.view().renames, 2);
}

#[test]
fn menu_accessory_columns_are_preserved_in_both_directions() {
    for rtl in [false, true] {
        let mut ui = Tester::new(
            AnnotatedMenu {
                annotated: true,
                rtl,
                ..Default::default()
            },
            500,
            320,
        )
        .unwrap();
        ui.click("File").unwrap();
        ui.settle().unwrap();
        let bounds = |label: &str| {
            ui.placed_nodes()
                .iter()
                .find(|node| node.paint.text.as_deref() == Some(label))
                .unwrap()
                .rect
        };
        let title = bounds("Rename document");
        let subtitle = bounds("Change the displayed file name");
        let trailing = bounds("Draft");
        let shortcut = bounds(&RENAME.label());
        assert!(subtitle[1] >= title[3]);
        if rtl {
            assert!(shortcut[2] <= trailing[0] && trailing[2] <= title[0]);
        } else {
            assert!(title[2] <= trailing[0] && trailing[2] <= shortcut[0]);
        }
        assert!(shortcut[2] - shortcut[0] > 20.);
    }
}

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
                                        menu_item(cx, "Unavailable")
                                            .disabled(true)
                                            .tooltip("Choose a document first");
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
                            column(cx).display(Display::None).children(|cx| {
                                menu_item(cx, "Copy hidden");
                            });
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
    if cfg!(target_os = "windows") {
        let unavailable = ui.find("Unavailable").unwrap();
        assert_menu_focus(&ui, "More", unavailable.id);
        ui.key("Enter").unwrap();
        assert!(ui.view().nested.is_open());
        ui.key("ArrowDown").unwrap();
    }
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
    ui.key("End").unwrap();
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
    if cfg!(target_os = "windows") {
        assert_menu_focus(
            &ui,
            "Context actions",
            ui.find("Unavailable action").unwrap().id,
        );
        ui.key("ArrowDown").unwrap();
    }
    assert_menu_focus(&ui, "Context actions", ui.find("Copy target").unwrap().id);
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().context_actions, 2);
    assert_eq!(ui.snapshot().focus, Some(target.id));
}

#[test]
fn unavailable_command_explains_itself_without_activating() {
    let mut ui = Tester::new(Demo::default(), 500, 340).unwrap();
    ui.key("Tab").unwrap();
    ui.key("ArrowDown").unwrap();
    ui.key("ArrowRight").unwrap();
    ui.key("End").unwrap();
    let row = ui
        .get_by_role(SemanticRole::MenuItem, "Unavailable")
        .unwrap();
    assert!(row.disabled);
    let (x, y) = center(&row);
    ui.move_pointer(x, y).unwrap();
    ui.advance(std::time::Duration::from_millis(601)).unwrap();
    let tip = ui
        .get_by_role(SemanticRole::Tooltip, "Choose a document first")
        .unwrap();
    assert!(tip.bounds[2] > tip.bounds[0]);
    let panel = ui.get_by_role(SemanticRole::Menu, "More").unwrap();
    assert_eq!(
        panel.active_descendant,
        cfg!(target_os = "windows").then_some(row.id)
    );
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert!(ui.view().nested.is_open());
    assert_eq!(ui.view().actions, 0);
}

#[test]
fn tester_operates_nested_drawn_menu_by_label() {
    let mut ui = Tester::new(Demo::default(), 500, 340).unwrap();
    ui.key("Tab").unwrap();
    ui.key("ArrowDown").unwrap();
    let labels = ["More", "Compact", "Large", "Copy", "Cut"]
        .map(str::to_owned)
        .to_vec();
    assert_eq!(ui.menu().unwrap(), Some(labels.clone()));
    assert!(ui.choose_menu_item(&["More", "Unavailable"]).is_err());
    assert_eq!(ui.menu().unwrap(), Some(labels.clone()));
    assert!(ui.view().nested.is_open());
    ui.close_menu().unwrap();
    assert_eq!(ui.menu().unwrap(), None);
    assert_eq!(ui.view().actions, 0);
    ui.key("ArrowDown").unwrap();
    ui.choose_menu_item(&["More", "Duplicate"]).unwrap();
    assert_eq!(ui.view().actions, 1);
    assert!(ui.menu().unwrap().is_none());
    assert!(ui.choose_menu_item(&["More", "Duplicate"]).is_err());
    ui.close_menu().unwrap();
}
