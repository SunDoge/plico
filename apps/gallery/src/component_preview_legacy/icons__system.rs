//! System symbols at regular, filled and natural sizes, with portable SVG fallbacks.
//! @name SF Symbols
use plico::prelude::*;
use plico_sf_symbols::{Options, SymbolOptions, Weight, legacy_symbol as symbol};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    row(cx).gap(18).align(Align::Center) + |cx| {
        symbol(
            cx,
            "folder",
            SymbolOptions {
                size: Some(28.),
                fallback: Some(&crate::icons::FOLDER),
                ..Default::default()
            },
        );
        symbol(
            cx,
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
            cx,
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
    };
}
