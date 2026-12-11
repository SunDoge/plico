//! Compare the same latency samples on linear and logarithmic axes.
//! @family Charts
use plico_tree::Ui;

use crate::charts::retained::latency;

use super::support::charts::with_chart_state;

pub(super) fn preview(ui: &mut Ui<'_>) {
    with_chart_state(ui, || true, latency);
}
