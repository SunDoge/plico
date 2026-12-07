//! Show a metric with its label and comparison.
//! @family Content

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    stat(cx, "Build time", "3m 42s", Some("18% faster this week"));
}
