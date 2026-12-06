use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| 0);
    let mut index = selected.get();
    segmented(cx, &mut index, &["Day", "Week", "Month"]);
    selected.set(index);
}
