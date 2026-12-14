//! Inspect the weight and fuel use of three vehicle classes.
//! @family Charts
use plico_tree::Ui;

use super::support::charts::chart_column;

pub(super) fn preview(ui: &mut Ui<'_>) {
    chart_column().show(ui, crate::charts::retained::scatter);
}
