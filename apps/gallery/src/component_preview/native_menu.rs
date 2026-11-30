//! Compare desktop menu triggers with the working in-canvas browser menu.
//! @family Overlays

use plico::{prelude::*, widgets::menu_button};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(PopoverState::default);
    let mut state = source.get();
    column(cx).gap(10).align(Align::Center) + |cx| {
        row(cx).gap(8).wrap(true).justify(Justify::Center) + |cx| {
            menu_button(cx, "Desktop menu").disabled(cfg!(target_arch = "wasm32")).items(actions);
            native_split_button(cx, "Desktop split").disabled(cfg!(target_arch = "wasm32")).items(actions);
        };
        menu(cx, &mut state, "In-canvas menu") + |cx| {
            menu_item(cx, "Duplicate");
        };
    };
    source.set(state);
}

fn actions() -> Vec<ContextMenuItem> {
    vec![ContextMenuCommand::new("duplicate", "Duplicate").into()]
}
