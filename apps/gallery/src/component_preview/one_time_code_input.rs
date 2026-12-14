use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(String::new, |code, ui| {
        column().width(300.).gap(12.).show(ui, |ui| {
            text("Verification code").show(ui);
            one_time_code_input("One-time code", code).show(ui);
            text(if code.len() == 6 {
                "Code complete"
            } else {
                "Enter or paste six digits"
            })
            .show(ui);
        });
    });
}
