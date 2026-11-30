use plico::{ContextMenuItem, prelude::*};
use plico_renderer::{
    SemanticPopup, SemanticRole, UiEvent,
    platform::{
        EffectCompletion, EffectPayload, EffectRequest, EffectResult, effect::MenuKeyboardFocus,
    },
};
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};

#[derive(Default)]
struct Demo {
    opened: usize,
    actions: usize,
    commands: Vec<String>,
}

fn entries() -> Vec<ContextMenuItem> {
    vec![
        ContextMenuCommand::new("copy", "Make a copy")
            .subtitle("Keep the original")
            .tooltip("A new version")
            .shortcut(Shortcut::primary("s").shift())
            .into(),
    ]
}

impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).padding(20.).children(|cx| {
            if let Some(selection) = menu_button(cx, "View").direction(Direction::Rtl).items(|| {
                self.opened += 1;
                entries()
            }) {
                self.commands.push(selection.command);
            }
            let save = native_split_button(cx, "Save").items(entries);
            self.actions += usize::from(save.action.clicked());
            if let Some(selection) = save.menu {
                self.commands.push(selection.command);
            }
            if let Some(selection) = button_base(cx, "Actions").padding(4.).native_menu(
                |cx| {
                    icon(cx, &plico::icons::CHEVRON_DOWN);
                },
                entries,
            ) {
                self.commands.push(selection.command);
            }
        });
    }
}

fn finish<V: HostView + 'static>(
    ui: &mut Tester<V>,
    request: EffectRequest,
    command: Option<&str>,
) {
    ui.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(command.map(str::to_owned)),
    })
    .unwrap();
}

#[test]
fn custom_button_face_opens_the_same_native_menu_by_pointer_and_keyboard() {
    let mut ui = Tester::new(Demo::default(), 320, 220).unwrap();
    let trigger = ui.get_by_role(SemanticRole::Button, "Actions").unwrap();
    assert_eq!(trigger.states.popup, Some(SemanticPopup::Menu));
    let [left, top, right, bottom] = trigger.bounds;
    let x = f64::from((left + right) / 2.);
    let y = f64::from((top + bottom) / 2.);
    ui.press_at(x, y).unwrap();
    let request = ui.take_effect().unwrap();
    ui.release_at(x, y).unwrap();
    finish(&mut ui, request, None);
    ui.key("ArrowDown").unwrap();
    let request = ui.take_effect().unwrap();
    assert!(
        matches!(&request.payload, EffectPayload::ContextMenuShow(menu) if menu.keyboard_focus == Some(MenuKeyboardFocus::First))
    );
    finish(&mut ui, request, Some("copy"));
    assert_eq!(ui.view().commands, ["copy"]);
}

#[derive(Default)]
struct FileTools {
    saves: usize,
    copies: usize,
}

impl HostView for FileTools {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        toolbar(cx).children(|cx| {
            button(cx).text("A long toolbar action");
            let save = native_split_button(cx, "Save")
                .aria_label("File options")
                .menu_label("Other save actions")
                .items_with_action(
                    |cx| {
                        icon(cx, &plico::icons::CHEVRON_DOWN);
                    },
                    entries,
                );
            self.saves += usize::from(save.action.clicked());
            self.copies += usize::from(save.menu.is_some());
        });
    }
}

#[test]
fn toolbar_split_arrow_anchors_to_more_and_delivers_to_its_original_owner() {
    let mut ui = Tester::new(FileTools::default(), 520, 250).unwrap();
    let group = ui.get_by_role(SemanticRole::Group, "File options").unwrap();
    assert_eq!(group.children.len(), 2);
    ui.resize(180, 250).unwrap();
    ui.settle().unwrap();
    assert!(ui.get_by_role(SemanticRole::Button, "Save").is_err());
    ui.click("More").unwrap();
    ui.settle().unwrap();
    ui.click("Save").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().saves, 1);
    assert!(ui.take_effect().is_none());

    let more = ui.get_by_role(SemanticRole::Button, "More").unwrap();
    ui.click("More").unwrap();
    ui.settle().unwrap();
    ui.click("Other save actions").unwrap();
    ui.settle().unwrap();
    let request = ui.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("unexpected effect");
    };
    assert_eq!(
        menu.position.as_ref().map(|at| [at.x, at.y]),
        Some([more.bounds[0].round() as i32, more.bounds[3].round() as i32])
    );
    finish(&mut ui, request, Some("copy"));
    assert_eq!((ui.view().saves, ui.view().copies), (1, 1));
}

#[derive(Default)]
struct DrawnSplit {
    menu: PopoverState,
}

impl HostView for DrawnSplit {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .direction(Direction::Rtl)
            .padding_x(160.)
            .padding_y(20.)
            .children(|cx| {
                split_button(cx, &mut self.menu, "Save")
                    .menu_width(120.)
                    .children(|cx| {
                        menu_item(cx, "Make a copy");
                    });
            });
    }
}

#[test]
fn drawn_split_menu_opens_on_press_and_aligns_to_the_rtl_arrow() {
    let mut ui = Tester::new(DrawnSplit::default(), 640, 260).unwrap();
    let action = ui.get_by_role(SemanticRole::Button, "Save").unwrap();
    let arrow = ui
        .get_by_role(SemanticRole::Button, "More options")
        .unwrap();
    let [left, top, right, bottom] = arrow.bounds;
    assert!(right <= action.bounds[0]);
    let x = f64::from((left + right) / 2.);
    let y = f64::from((top + bottom) / 2.);
    ui.press_at(x, y).unwrap();
    assert!(ui.view().menu.is_open());
    ui.release_at(x, y).unwrap();
    ui.settle().unwrap();
    let panel = ui.get_by_role(SemanticRole::Menu, "More options").unwrap();
    assert!((panel.bounds[2] - right).abs() < 1., "{panel:?}");
    ui.press_at(x, y).unwrap();
    assert!(!ui.view().menu.is_open());
    ui.release_at(x, y).unwrap();
}

#[test]
fn the_outer_corners_and_keyboard_focus_follow_rtl_segment_order() {
    let mut ui = Tester::new(DrawnSplit::default(), 640, 260).unwrap();
    let segment = |ui: &Tester<DrawnSplit>, label| {
        let bounds = ui.get_by_role(SemanticRole::Button, label).unwrap().bounds;
        ui.placed_nodes()
            .iter()
            .find(|node| node.rect == bounds && node.paint.flags.joined_edge().is_some())
            .unwrap()
            .paint
            .clone()
    };
    let action = segment(&ui, "Save");
    let arrow = segment(&ui, "More options");
    assert_eq!(action.border_radii.top_left, 0.);
    assert!(action.border_radii.top_right > 0.);
    assert!(arrow.border_radii.bottom_left > 0.);
    assert_eq!(arrow.border_radii.bottom_right, 0.);
    assert_eq!(action.outline_width, 0.);
    assert_eq!(arrow.outline_width, 0.);

    ui.key("Tab").unwrap();
    ui.settle().unwrap();
    assert_eq!(segment(&ui, "Save").outline_width, 2.);
    assert_eq!(segment(&ui, "More options").outline_width, 0.);
    ui.key("ArrowLeft").unwrap();
    ui.settle().unwrap();
    assert_eq!(segment(&ui, "Save").outline_width, 0.);
    assert_eq!(segment(&ui, "More options").outline_width, 2.);
}

#[derive(Default)]
struct ButtonMetrics {
    drawn: PopoverState,
    primary: PopoverState,
    keep_accent: bool,
}

impl HostView for ButtonMetrics {
    fn theme(&self) -> Theme {
        let mut theme = Theme::light();
        if self.keep_accent {
            theme.inactive_accent = Some(theme.accent);
        }
        theme
    }

    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        row(cx)
            .padding(20.)
            .gap(8.)
            .align(Align::Center)
            .children(|cx| {
                button(cx).text("Plain");
                cx.memo((), |cx| {
                    button(cx).primary().text("Primary");
                });
                split_button(cx, &mut self.drawn, "Drawn")
                    .menu_label("Drawn arrow")
                    .children(|_| {});
                native_split_button(cx, "Native")
                    .menu_label("Native arrow")
                    .items(entries);
                primary_split_button(cx, &mut self.primary, "Emphasized").children(|_| {});
            });
    }
}

#[test]
fn primary_faces_follow_window_appearance_without_moving_the_controls() {
    let mut ui = Tester::new(ButtonMetrics::default(), 800, 140).unwrap();
    let paint = |ui: &Tester<ButtonMetrics>, role, label| {
        let bounds = ui.get_by_role(role, label).unwrap().bounds;
        let background = ui
            .placed_nodes()
            .iter()
            .find(|node| node.rect == bounds && node.paint.background.is_some())
            .unwrap()
            .paint
            .background;
        (bounds, background)
    };
    let primary = |ui: &Tester<ButtonMetrics>| paint(ui, SemanticRole::Button, "Primary");
    let split = |ui: &Tester<ButtonMetrics>| paint(ui, SemanticRole::Group, "Emphasized");
    let normal = paint(&ui, SemanticRole::Button, "Plain").1;
    let active = primary(&ui);
    let split_active = split(&ui);
    assert_ne!(active.1, normal);
    assert_eq!(split_active.1, active.1);

    ui.dispatch_event(UiEvent::Focus(false)).unwrap();
    ui.settle().unwrap();
    assert_eq!(primary(&ui), (active.0, normal));
    assert_eq!(split(&ui), (split_active.0, normal));
    ui.dispatch_event(UiEvent::Focus(true)).unwrap();
    ui.settle().unwrap();
    assert_eq!(primary(&ui), active);
    assert_eq!(split(&ui), split_active);

    ui.update_view(|view| view.keep_accent = true).unwrap();
    ui.dispatch_event(UiEvent::Focus(false)).unwrap();
    ui.settle().unwrap();
    assert_eq!(primary(&ui), active);
    assert_eq!(split(&ui), split_active);
}

#[test]
fn a_native_menu_preserves_the_primary_face_during_focus_transfer() {
    let mut ui = Tester::new(ButtonMetrics::default(), 800, 140).unwrap();
    let background = |ui: &Tester<ButtonMetrics>| {
        let bounds = ui
            .get_by_role(SemanticRole::Button, "Primary")
            .unwrap()
            .bounds;
        ui.placed_nodes()
            .iter()
            .find(|node| node.rect == bounds && node.paint.background.is_some())
            .unwrap()
            .paint
            .background
    };
    let active = background(&ui);
    ui.click("Native arrow").unwrap();
    let menu = ui.take_effect().unwrap();
    ui.dispatch_event(UiEvent::Focus(false)).unwrap();
    ui.settle().unwrap();
    assert_eq!(background(&ui), active);
    finish(&mut ui, menu, None);
    ui.settle().unwrap();
    assert_ne!(background(&ui), active);
    ui.dispatch_event(UiEvent::Focus(true)).unwrap();
    ui.settle().unwrap();
    assert_eq!(background(&ui), active);
}

#[test]
fn split_buttons_share_regular_control_height_and_arrow_width() {
    let ui = Tester::new(ButtonMetrics::default(), 700, 140).unwrap();
    let height = |role, label| {
        let [_, top, _, bottom] = ui.get_by_role(role, label).unwrap().bounds;
        bottom - top
    };
    let width = |label| {
        let [left, _, right, _] = ui.get_by_role(SemanticRole::Button, label).unwrap().bounds;
        right - left
    };
    let normal = height(SemanticRole::Button, "Plain");
    assert_eq!(height(SemanticRole::Group, "Drawn"), normal);
    assert_eq!(height(SemanticRole::Group, "Native"), normal);
    assert_eq!(
        height(SemanticRole::Group, "Emphasized"),
        height(SemanticRole::Button, "Primary")
    );
    assert_eq!(width("Drawn arrow"), width("Native arrow"));
}

#[test]
fn menu_uses_visual_anchor_and_tracks_completion_and_keyboard_focus() {
    let mut ui = Tester::new(Demo::default(), 320, 190).unwrap();
    let trigger = ui.get_by_role(SemanticRole::Button, "View").unwrap();
    assert_eq!(trigger.states.popup, Some(SemanticPopup::Menu));
    assert_eq!(trigger.states.expanded, Some(false));
    let [left, top, right, bottom] = trigger.bounds;
    let x = f64::from((left + right) * 0.5);
    let y = f64::from((top + bottom) * 0.5);
    ui.press_at(x, y).unwrap();
    let request = ui.take_effect().expect("pointer press opens the menu");
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("unexpected effect")
    };
    assert!(menu.right_to_left);
    let command = menu.items[0].as_command().unwrap();
    let details = command.details.unwrap();
    assert_eq!(details.subtitle.as_deref(), Some("Keep the original"));
    assert_eq!(details.tooltip.as_deref(), Some("A new version"));
    assert_eq!(
        details.shortcut.as_ref().unwrap().label,
        Shortcut::primary("s").shift().label()
    );
    assert_eq!(
        menu.position.as_ref().map(|at| [at.x, at.y]),
        Some([right.round() as i32, bottom.round() as i32])
    );
    assert_eq!(menu.keyboard_focus, None);
    ui.release_at(x, y).unwrap();
    assert!(ui.take_effect().is_none());
    assert_eq!(
        ui.get_by_role(SemanticRole::Button, "View")
            .unwrap()
            .states
            .expanded,
        Some(true)
    );
    finish(&mut ui, request, None);
    assert_eq!(
        ui.get_by_role(SemanticRole::Button, "View")
            .unwrap()
            .states
            .expanded,
        Some(false)
    );
    assert!(ui.view().commands.is_empty());

    ui.key("ArrowUp").unwrap();
    let request = ui
        .take_effect()
        .expect("Up opens the focused control's menu");
    assert!(
        matches!(&request.payload, EffectPayload::ContextMenuShow(menu) if menu.keyboard_focus == Some(MenuKeyboardFocus::Last))
    );
    finish(&mut ui, request, Some("copy"));
    assert_eq!(ui.view().commands, ["copy"]);
    assert_eq!(ui.view().opened, 2);
    assert!(ui.take_effect().is_none());
}

#[test]
fn split_button_routes_the_default_action_and_the_menu_separately() {
    let mut ui = Tester::new(Demo::default(), 320, 190).unwrap();
    ui.execute(Command::Focus {
        role: "button".into(),
        label: "Save".into(),
        occurrence: None,
    })
    .unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().actions, 1);
    assert!(ui.take_effect().is_none());
    ui.key("ArrowRight").unwrap();
    ui.key("ArrowDown").unwrap();
    let request = ui
        .take_effect()
        .expect("Down opens the arrow segment's menu");
    assert!(
        matches!(&request.payload, EffectPayload::ContextMenuShow(menu) if menu.position.is_some() && menu.keyboard_focus == Some(MenuKeyboardFocus::First))
    );
    finish(&mut ui, request, Some("copy"));
    assert_eq!(ui.view().actions, 1);
    assert_eq!(ui.view().commands, ["copy"]);
}
