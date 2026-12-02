//! Inspect the weight and fuel use of three vehicle classes.
//! @family Charts
use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx)
        .width_percent(100.)
        .gap(8.)
        .children(crate::charts::scatter);
}
