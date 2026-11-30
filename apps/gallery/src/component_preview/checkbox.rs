use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let checked = cx.state(|| false);
    let mut value = checked.get();
    checkbox(cx, "Accept the terms", &mut value);
    checked.set(value);
}
