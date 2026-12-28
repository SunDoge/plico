//! Show a transient message using the toast host.
//! @family Feedback

use plico_tree::prelude::*;

#[plico_tree::component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(ToastHost::default, |toasts, ui| {
        button("Save project")
            .on_click(|| {
                toasts.add(Toast::message("Project saved"));
            })
            .show(ui);
        toast_viewport(toasts).show(ui);
    });
}
