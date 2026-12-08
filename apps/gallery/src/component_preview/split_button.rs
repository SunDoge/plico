//! A primary export action and an attached menu for alternative formats.
//! @family Overlays

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, "None"),
        |(open, selected), ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                let action = split_button("Export", open).show(ui, &["Export as SVG"]);
                match action {
                    Some(SplitAction::Primary) => *selected = "PNG",
                    Some(SplitAction::Menu(0)) => *selected = "SVG",
                    _ => {}
                }
                fmt!("Format: {selected}").color(Color::Muted).show(ui);
            });
        },
    );
}
