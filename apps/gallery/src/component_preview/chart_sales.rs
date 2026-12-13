//! Select a month or shuffle the animated sales bars.
//! @family Charts
use plico_tree::Ui;

use crate::charts::retained::{Sales, sales};

use super::support::charts::with_chart_state;

pub(super) fn preview(ui: &mut Ui<'_>) {
    with_chart_state(ui, Sales::default, sales);
}
