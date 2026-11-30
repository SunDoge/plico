use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    avatar(cx).name("Robin Chen").size(52.);
}
