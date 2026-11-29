use plico::{ContextMenuItem, prelude::*};
use plico_renderer::{
    SemanticPopup, SemanticRole,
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
    vec![ContextMenuItem::Item {
        id: "copy".into(),
        label: "Make a copy".into(),
        enabled: true,
        checked: false,
    }]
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
        });
    }
}

fn finish(ui: &mut Tester<Demo>, request: EffectRequest, command: Option<&str>) {
    ui.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(command.map(str::to_owned)),
    })
    .unwrap();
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
