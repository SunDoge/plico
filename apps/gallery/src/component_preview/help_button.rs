//! Open help for the current setting.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(false, |help, ui| {
        column().gap(8.).show(ui, |ui| {
            control_row(10.).show(ui, |ui| {
                text("Private browsing").show(ui);
                plico_ui::help_button("About private browsing").toggle_on_click(help).show(ui);
            });
            if *help {
                text("Visited pages stay out of History.").color(Color::Muted).show(ui);
            }
        });
    });
}
