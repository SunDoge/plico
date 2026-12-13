//! Inspect a live sample with the pointer or the arrow keys.
//! @family Charts
use plico_tree::Ui;

use crate::charts::retained::live;

use super::support::charts::with_chart_state;

pub(super) fn preview(ui: &mut Ui<'_>) {
    with_chart_state(ui, || None, live);
}
