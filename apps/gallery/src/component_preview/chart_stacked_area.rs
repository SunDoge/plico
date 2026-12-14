//! Compare weekly traffic by volume or share.
//! @family Charts
use plico_tree::Ui;

use crate::charts::retained::visits;

use super::support::charts::with_chart_state;

pub(super) fn preview(ui: &mut Ui<'_>) {
    with_chart_state(ui, || 0, visits);
}
