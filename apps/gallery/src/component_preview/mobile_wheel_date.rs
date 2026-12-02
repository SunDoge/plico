//! Pick a calendar day with Cupertino wheels or a Material calendar.
//! @family Controls
use plico::{
    prelude::*,
    widgets::mobile::{Look, wheel_date_picker},
};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let style = cx.state(|| 0);
    let date = cx.state(|| CalendarDate::new(2024, 1, 31).unwrap());
    let mut index = style.get();
    segmented_control(cx, &mut index, &["Cupertino", "Material"])
        .label("Appearance")
        .changed();
    style.set(index);
    let mut day = date.get();
    wheel_date_picker(
        cx,
        &mut day,
        if index == 0 {
            Look::Cupertino
        } else {
            Look::Material
        },
    );
    date.set(day);
    text!(cx, "{day}");
}
