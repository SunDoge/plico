use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let value = cx.state(|| 3.);
    let mut number = value.get();
    number_input(cx, "Copies", &mut number, 1., 99., 1.);
    value.set(number);
}
