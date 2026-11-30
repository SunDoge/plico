use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let value = cx.state(|| "Plico".to_owned());
    let mut input = value.get();
    text_input_string(cx, "Project name", &mut input).width(220);
    value.set(input);
}
