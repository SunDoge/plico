use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let owner = cx.state(|| "Plico".to_owned());
    let mut value = owner.get();
    form(cx, |cx| {
        field(cx, "Project name").description("Shown in the workspace.") + |cx| {
            text_input_string(cx, "", &mut value).width(220);
        };
    });
    owner.set(value);
}
