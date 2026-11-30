//! Type a city name and choose a suggested completion.
//! @family Controls

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let query = cx.state(String::new);
    let mut value = query.get();
    autocomplete(
        cx,
        "City",
        &mut value,
        &["Hong Kong", "Kyoto", "Tokyo", "Taipei"],
    );
    query.set(value);
}
