//! Trigger hints stay dismissed when their popup returns focus.
//! @name Popup triggers
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let settings = cx.state(PopoverState::default);
    let actions = cx.state(PopoverState::default);
    let mut panel = settings.get();
    let mut menu_state = actions.get();
    row(cx).gap(8) + |cx| {
        button(cx).text("First");
        tooltip(cx, "Workspace preferences") + |cx| {
            popover(cx, &mut panel, "Settings") + |cx| {
                button(cx).text("Appearance");
            };
        };
        tooltip(cx, "System commands") + |cx| {
            plico::widgets::menu_button(cx, "Desktop actions").disabled(cfg!(target_arch = "wasm32"))
                .items(|| vec![ContextMenuCommand::new("copy", "Copy").into()]);
        };
        tooltip(cx, "Available commands") + |cx| {
            menu(cx, &mut menu_state, "Actions") + |cx| {
                menu_item(cx, "Duplicate");
            };
        };
    };
    settings.set(panel);
    actions.set(menu_state);
}
