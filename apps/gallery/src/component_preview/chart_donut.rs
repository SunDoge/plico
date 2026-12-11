//! Point at a platform to see its share of users.
//! @family Charts
use plico_tree::Ui;

use crate::charts::retained::donut;

use super::support::charts::with_chart_state;

pub(super) fn preview(ui: &mut Ui<'_>) {
    with_chart_state(ui, || None, donut);
}
