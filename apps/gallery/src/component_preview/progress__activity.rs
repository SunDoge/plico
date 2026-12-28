//! Compare progress with a known length to activity of unknown duration.
//! @name Activity

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(false, |show_second, ui| {
        column().width(220.).gap(10.).show(ui, |ui| {
            text("Receiving").show(ui);
            progress_bar("Receiving", -1.).show(ui);
            text("Sending").show(ui);
            progress_bar("Sending", -1.).reverse(true).show(ui);
            control_row(8.).show(ui, |ui| {
                spinner(24.).label("Primary activity").color(Color::Accent).show(ui);
                if *show_second {
                    spinner(24.).label("Secondary activity").color(Color::Accent).show(ui);
                }
            });
            checkbox("Show second spinner", show_second).show(ui);
        });
    });
}
