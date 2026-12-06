//! Edit multiple lines of wrapping text.
//! @family Controls

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let notes = cx.state(|| "Add an example\nReview the release notes".to_owned());
    let mut value = notes.get();
    text_area(cx, "Notes", &mut value).width(240).height(116);
    notes.set(value);
}
