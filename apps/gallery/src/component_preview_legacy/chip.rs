use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let status = cx.state(|| true);
    let mut active = status.get();
    chip(cx, "Release notes", &mut active);
    status.set(active);
}
