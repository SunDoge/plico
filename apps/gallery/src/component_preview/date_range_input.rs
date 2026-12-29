use plico_tree::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(None, |value, ui| {
        let month = plico::CalendarDate::new(2026, 12, 1).unwrap();
        column().height(350.).max_height(Length::Percent(100.)).child(date_range_input("Travel dates", value, month))
            .show(ui);
    });
}
