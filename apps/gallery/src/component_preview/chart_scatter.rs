//! Inspect the weight and fuel use of three vehicle classes.
//! @family Charts
use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    column()
        .width_full()
        .gap(8.)
        .show(ui, crate::charts::retained::scatter);
}
