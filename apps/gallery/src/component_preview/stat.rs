//! Show a metric with its label and comparison.
//! @family Content

use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    stat("Build time", "3m 42s", Some("18% faster this week")).show(ui);
}
