use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || plico::CalendarDate::new(2026, 11, 30).expect("valid initial value"),
        |value, ui| {
            column().height(350.).max_height(Length::Percent(100.)).show(ui, |ui| {
                date_input("Publish date", value).show(ui);
            });
        },
    );
}
