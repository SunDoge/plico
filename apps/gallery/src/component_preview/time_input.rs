use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| plico::TimeOfDay::new(9, 30).expect("valid time"));
    let mut value = selected.get();
    time_input(cx, "Start time", &mut value);
    selected.set(value);
}
