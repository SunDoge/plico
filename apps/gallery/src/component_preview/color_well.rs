use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || Color::Literal(0x7455ab),
        |color, ui| {
            column().height(350.).max_height(Length::Percent(100.)).align(Align::Start).show(ui, |ui| {
                color_well("Accent color", color).show(ui);
            });
        },
    );
}
