//! Compare progress with a known length to activity of unknown duration.
//! @name Activity

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |show_second, ui| {
            column().width(220.).gap(10.).show(ui, |ui| {
                text("Receiving").show(ui);
                progress_bar(ui, "Receiving", -1., ProgressOptions::default());
                text("Sending").show(ui);
                progress_bar(
                    ui,
                    "Sending",
                    -1.,
                    ProgressOptions {
                        reverse: true,
                        ..Default::default()
                    },
                );
                row().align(Align::Center).gap(8.).show(ui, |ui| {
                    spinner_with(ui, "Primary activity", 24., Color::Accent);
                    if *show_second {
                        spinner_with(ui, "Secondary activity", 24., Color::Accent);
                    }
                });
                checkbox("Show second spinner", show_second).show(ui);
            });
        },
    );
}
