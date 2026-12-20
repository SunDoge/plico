//! Open help for the current setting.
//! @family Controls

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |help, ui| {
            column().gap(8.).show(ui, |ui| {
                row().gap(10.).align(Align::Center).show(ui, |ui| {
                    text("Private browsing").show(ui);
                    if plico_ui::help_button("About private browsing")
                        .show(ui)
                        .clicked()
                    {
                        *help = !*help;
                        ui.request_rebuild();
                    }
                });
                if *help {
                    text("Visited pages stay out of History.")
                        .color(Color::Muted)
                        .show(ui);
                }
            });
        },
    );
}
