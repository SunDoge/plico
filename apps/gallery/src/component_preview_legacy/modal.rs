//! Open a dialog and dismiss it with its button or Escape.
//! @family Overlays

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(ModalState::default);
    let mut dialog = state.get();
    if button(cx).text("Open dialog").clicked() {
        dialog.open();
    }
    modal(cx, &mut dialog).title("Workspace") + |cx| {
        text(cx, "Changes are saved locally.");
        if button(cx).text("Done").primary().clicked() {
            cx.close_modal();
        }
    };
    state.set(dialog);
}
