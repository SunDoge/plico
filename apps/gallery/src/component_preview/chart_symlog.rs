//! Adjust the linear region of a symmetric logarithmic scale.
//! @family Charts
use plico_tree::Ui;

use crate::charts::retained::signed;

use super::support::charts::with_chart_state;

pub(super) fn preview(ui: &mut Ui<'_>) {
    with_chart_state(ui, || 0, signed);
}
