use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let enabled = cx.state(|| true);
    let mut value = enabled.get();
    switch(cx, "Notifications", &mut value);
    enabled.set(value);
}
