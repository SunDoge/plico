use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| 1);
    let mut page = selected.get();
    pagination(cx, &mut page, 5);
    selected.set(page);
}
