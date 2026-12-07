//! Remove a removable tag by selecting its close button.
//! @family Feedback

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let removed = cx.state(|| false);
    if removed.get() {
        if button(cx).text("Restore tag").clicked() {
            removed.set(false);
        }
    } else if tag(cx, "Rust") {
        removed.set(true);
    }
}
