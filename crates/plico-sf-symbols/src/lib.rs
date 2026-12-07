//! macOS system symbol artwork and portable named icons.
//! Adapted from MyGO plugins/sfsymbols, MIT, revision 2b2ff53d.
//! The host supplies the symbol catalog and artwork at runtime.
use plico::{Bitmap, Color, SvgAsset, UiContext, component, widgets};
use std::sync::OnceLock;

mod retained;
pub use retained::symbol;

#[cfg(any(target_os = "macos", test))]
mod cache;
#[cfg(any(target_os = "macos", test))]
mod catalog;
#[cfg(target_os = "macos")]
mod macos;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    UltraLight,
    Thin,
    Light,
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Options {
    /// Preserve the relative sizes of different symbols at the same point size.
    pub natural: bool,
    pub weight: Weight,
}

/// Whether this host supports system SF Symbols.
pub fn available() -> bool {
    #[cfg(target_os = "macos")]
    return objc2::available!(macos = 11.0);
    #[cfg(not(target_os = "macos"))]
    false
}

/// Installed symbol names in system catalog order. Empty when the catalog is unavailable.
pub fn names() -> &'static [String] {
    #[cfg(target_os = "macos")]
    return macos::names();
    #[cfg(not(target_os = "macos"))]
    &[]
}

/// Retrieve an immutable shared, straight-alpha RGBA bitmap. The physical edge is clamped to 8–512.
pub fn image(name: &str, px: u32, rgba: [u8; 4], options: Options) -> Option<Bitmap> {
    #[cfg(target_os = "macos")]
    return macos::image(name, px, rgba, options);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (name, px, rgba, options);
        None
    }
}

#[derive(Clone, Copy, Default)]
pub struct SymbolOptions<'a> {
    /// Logical edge length. Defaults to the theme's font size.
    pub size: Option<f32>,
    /// Defaults to the theme's foreground color.
    pub color: Option<Color>,
    pub drawing: Options,
    /// Prefer the filled variant when the operating system supplies it.
    pub fill: bool,
    /// Optional artwork to use when the system does not supply the symbol.
    pub fallback: Option<&'a SvgAsset>,
}

fn preferred<T>(name: &str, fill: bool, mut lookup: impl FnMut(&str) -> Option<T>) -> Option<T> {
    if fill && let Some(filled) = lookup(&format!("{name}.fill")) {
        return Some(filled);
    }
    lookup(name)
}

fn native_symbol(
    name: &str,
    side: f32,
    scale: f64,
    rgba: [u8; 4],
    fill: bool,
    drawing: Options,
) -> Option<Bitmap> {
    if side <= 0. || !available() {
        return None;
    }
    let px = (f64::from(side) * if scale > 0. { scale } else { 1. }).ceil() as u32;
    preferred(name, fill, |candidate| image(candidate, px, rgba, drawing))
}

/// Used by the legacy Gallery shell during its migration.
#[doc(hidden)]
#[component]
pub fn legacy_symbol(cx: &mut UiContext, name: &str, options: SymbolOptions<'_>) {
    let theme = cx.theme();
    let font_size = theme.metrics.font_size;
    let side = options
        .size
        .unwrap_or(if font_size == 0 {
            13.
        } else {
            f32::from(font_size)
        })
        .max(0.);
    let color = options.color.unwrap_or(Color::Foreground);
    let frame = native_symbol(
        name,
        side,
        cx.device_scale(),
        theme.resolve_rgba(color).to_be_bytes(),
        options.fill,
        options.drawing,
    );
    widgets::column(cx)
        .width(side)
        .height(side)
        .shrink(0.)
        .children(|cx| {
            if let Some(frame) = frame {
                widgets::bitmap(cx, &frame)
                    .size(side, side)
                    .aria_label(name);
            } else if let Some(asset) = options.fallback {
                widgets::icon(cx, asset)
                    .size(side, side)
                    .color(color)
                    .aria_label(name);
            } else {
                static EMPTY: OnceLock<Bitmap> = OnceLock::new();
                let empty = EMPTY.get_or_init(|| Bitmap::from_rgba(1, 1, vec![0; 4]).unwrap());
                widgets::bitmap(cx, empty).size(side, side).aria_label(name);
            }
        });
}

#[cfg(test)]
mod tests;
