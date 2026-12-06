//! Open a modal alert and choose whether to continue.
//! @family Overlays

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let dialog = cx.state(ModalState::default);
    let selection = cx.state(|| "No response");
    let mut state = dialog.get();
    column(cx).gap(12).align(Align::Center) + |cx| {
        if button(cx).text("Archive project").clicked() {
            state.open();
        }
        text(cx, selection.get());
    };
    match alert_dialog(cx, &mut state, "Archive project?", "You can restore it later.", &["Cancel", "Archive"]) {
        0 => selection.set("Cancelled"),
        1 => selection.set("Archived"),
        _ => {}
    }
    dialog.set(state);
}
