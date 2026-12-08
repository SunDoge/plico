//! Move the glass selection lens between tabs.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0usize,
        |selected, ui| {
            column().width_full().max_width(px(400.)).padding(14.).gap(12.).align(Align::Center).radius(14.)
                .background(Color::Literal(0xe7dcdd)).show(ui, |ui| {
                    liquid::tabs(ui, selected, &["Today", "Week", "Month"], 70.);
                    text(["Daily view", "Weekly view", "Monthly view"][*selected]).show(ui);
                });
        },
    );
}
