//! Platform-sized switch with an animated track and thumb.
//! @family Controls
use plico::{
    prelude::*,
    widgets::mobile::{Look, mobile_switch},
};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let appearance = cx.state(|| 0);
    let value = cx.state(|| false);
    let changes = cx.state(|| 0u32);
    let mut index = appearance.get();
    segmented_control(cx, &mut index, &["Cupertino", "Material"])
        .label("Appearance")
        .changed();
    appearance.set(index);
    let look = if index == 0 {
        Look::Cupertino
    } else {
        Look::Material
    };
    let mut on = value.get();
    row(cx).align(Align::Center).gap(12).children(|cx| {
        text(cx, "Notifications");
        if mobile_switch(cx, "Notifications", &mut on, look) {
            changes.set(changes.get() + 1);
        }
    });
    value.set(on);
    text!(cx, "Changes: {}", changes.get());
}
