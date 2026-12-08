use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || plico::TimeOfDay::new(9, 30).expect("valid initial value"),
        |value, ui| {
            time_input("Start time", value).show(ui);
        },
    );
}
