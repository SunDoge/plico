//! Navigate settings headers with the keyboard and edit the controls inside each section.
//! @name Preferences
//! @tall

// MyGO examples/gallery/main.go, controls / Disclosure (2b2ff53d, MIT).
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || ([false, true, false, false], [false; 2]),
        |([advanced, general, privacy, keyboard], [verbose, share]), ui| {
            column().width_full().max_width(480.).gap(12.).show(ui, |ui| {
                collapsible("Advanced options", advanced).show(ui, |ui| {
                    checkbox("Verbose logging", verbose).show(ui);
                });
                accordion().show(ui, |ui| {
                    accordion_item("General", general).show(ui, |ui| {
                        text("Startup, appearance and updates.").show(ui);
                    });
                    accordion_item("Privacy", privacy).show(ui, |ui| {
                        checkbox("Share usage data", share).show(ui);
                    });
                    accordion_item("Keyboard", keyboard).show(ui, |ui| {
                        text("Up and Down move between the headers, as do Home and End; Enter and Space open and close them.")
                            .color(Color::Muted).show(ui);
                    });
                });
            });
        },
    );
}
