//! System symbols at regular, filled and natural sizes, with portable SVG fallbacks.
//! @name SF Symbols
use plico_sf_symbols::{Options, SymbolOptions, Weight, symbol};
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    row().gap(18.).align(Align::Center).show(ui, |ui| {
        symbol(
            ui,
            "folder",
            SymbolOptions {
                size: Some(28.),
                fallback: Some(&crate::icons::FOLDER),
                ..Default::default()
            },
        );
        symbol(
            ui,
            "archivebox",
            SymbolOptions {
                size: Some(36.),
                color: Some(Color::rgba(168, 81, 33, 255)),
                fill: true,
                fallback: Some(&crate::icons::ARCHIVE),
                ..Default::default()
            },
        );
        symbol(
            ui,
            "message",
            SymbolOptions {
                size: Some(32.),
                drawing: Options {
                    natural: true,
                    weight: Weight::Bold,
                },
                fallback: Some(&crate::icons::MESSAGE_SQUARE),
                ..Default::default()
            },
        );
    });
}
