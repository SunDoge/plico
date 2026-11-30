use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    tooltip(cx, "Exports a copy of the current project.")
        .children(|cx| button(cx).text("Export").response());
}
