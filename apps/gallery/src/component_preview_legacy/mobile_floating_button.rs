//! Floating action with Cupertino and Material press feedback.
//! @family Navigation
use plico::{
    prelude::*,
    widgets::mobile::{Look, floating_button},
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let platform = cx.state(|| 0);
    let count = cx.state(|| 0u32);
    let mut index = platform.get();
    column(cx).align(Align::Center).gap(16) + |cx| {
        segmented_control(cx, &mut index, &["Cupertino", "Material"]).label("Appearance").changed();
        if floating_button(cx, "Add folder", Some(&crate::icons::PLUS),
            if index == 0 { Look::Cupertino } else { Look::Material }) {
            count.set(count.get() + 1);
        }
        text!(cx, "Folders: {}", count.get());
    };
    platform.set(index);
}
