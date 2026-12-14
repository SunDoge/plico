use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || None,
        |value, ui| {
            let month = plico::CalendarDate::new(2026, 12, 1).unwrap();
            column().gap(12.).show(ui, |ui| {
                text("Select a stay").show(ui);
                range_calendar(value, month).months(1).show(ui);
            });
        },
    );
}
