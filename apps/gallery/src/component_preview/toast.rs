//! Show a transient message using the toast host.
//! @family Feedback

use plico_tree::prelude::*;

#[plico_tree::component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(ToastHost::default, |toasts, ui| {
        if button("Save project").show(ui).clicked() {
            toasts.add(Toast::message("Project saved"));
            ui.request_rebuild();
        }
        toast_viewport(toasts).show(ui);
    });
}
