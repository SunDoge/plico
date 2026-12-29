//! Save twice to restart the notification. Hover over it to pause the timer.

use plico_tree::prelude::*;
use plico_ui::nova;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let saved = nova::button("Save project").primary().show(ui).clicked();
    let message = saved.then(|| Toast::message("Project saved"));
    nova::toast_region(message, "Close notification", &plico::icons::X).show(ui);
}
