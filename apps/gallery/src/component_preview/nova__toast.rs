//! Save twice to restart the notification. Hover over it to pause the timer.

use plico_shadcn as shadcn;
use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let saved = shadcn::button("Save project").primary().show(ui).clicked();
    let message = saved.then(|| Toast::message("Project saved"));
    shadcn::toast_region(message, "Close notification", &plico::icons::X).show(ui);
}
