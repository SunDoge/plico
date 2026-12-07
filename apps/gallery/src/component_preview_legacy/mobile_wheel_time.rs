//! Choose a time with wheels using the region's hour cycle.
//! @family Controls
use crate::i18n::{Language, catalog};
use plico::{prelude::*, widgets::mobile::wheel_time_picker};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let region = cx.state(|| 0);
    let selection = cx.state(|| TimeOfDay::new(11, 45).unwrap());
    let mut index = region.get();
    segmented_control(cx, &mut index, &["English (US)", "Chinese (China)"])
        .label("Region")
        .changed();
    region.set(index);
    let mut time = selection.get();
    let language = if index == 0 {
        Language::English
    } else {
        Language::Chinese
    };
    cx.localized(catalog(language), |cx| wheel_time_picker(cx, &mut time));
    selection.set(time);
    text!(cx, "{time}");
}
