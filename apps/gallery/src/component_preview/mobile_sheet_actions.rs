//! A platform-styled list of actions and cancellation choices.
//! @family Overlays
use plico::{
    prelude::*,
    widgets::mobile::{ActionSheetOptions, Look, SheetAction, action_sheet},
};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| false);
    let platform = cx.state(|| 0);
    let selected = cx.state(|| "");
    let mut index = platform.get();
    segmented_control(cx, &mut index, &["Cupertino", "Material"])
        .label("Appearance")
        .changed();
    platform.set(index);
    let look = if index == 0 {
        Look::Cupertino
    } else {
        Look::Material
    };
    let mut open = state.get();
    if button(cx).text("Manage photo").clicked() {
        open = true;
    }
    let actions = [
        SheetAction {
            label: "Share",
            destructive: false,
            disabled: false,
        },
        SheetAction {
            label: "Move",
            destructive: false,
            disabled: true,
        },
        SheetAction {
            label: "Delete",
            destructive: true,
            disabled: false,
        },
    ];
    if let Some(i) = action_sheet(
        cx,
        &mut open,
        &actions,
        ActionSheetOptions {
            title: "Photo",
            message: "Choose an action",
            look,
            ..Default::default()
        },
    ) {
        selected.set(actions[i].label);
    }
    state.set(open);
    if !selected.get().is_empty() {
        text!(cx, "Selected: {}", selected.get());
    }
}
