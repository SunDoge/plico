use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(ModalState::default);
    let mut dialog = state.get();
    column(cx).gap(8).align(Align::Start) + |cx| {
        tooltip(cx, "Exports a copy of the current project.") + |cx| {
            if button(cx).text("Export").clicked() {
                dialog.open();
            }
        };
        tooltip(cx, "Choose a destination to publish.") + |cx| {
            button(cx).text("Publish").disabled(true);
        };
    };
    modal(cx, &mut dialog).title("Export project") + |cx| {
        tooltip(cx, "Connect a printer first.") + |cx| {
            button(cx).text("Print").disabled(true);
        };
        if button(cx).text("Done").clicked() {
            cx.close_modal();
        }
    };
    state.set(dialog);
}
