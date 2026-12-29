//! Animated [Kubai](https://icons.kubai.design) artwork for Plico.
//!
//! ```
//! use plico_kubai::{icon, layered, line};
//! use plico_tree::prelude::{Color, Component, Ui, component};
//!
//! #[component]
//! fn toolbar(ui: &mut Ui<'_>, saved: bool) {
//!     icon(line::copy()).color(Color::Foreground).show(ui);
//!     icon(layered::bookmark()).selected(saved).square(32.).show(ui);
//! }
//! ```
//!
//! Name the icons you use directly. Referencing a family's `ALL` table
//! intentionally retains its entire catalog in the binary.

use std::hash::Hash;

use plico::Color;
use plico_tree::Key;

pub use kubai_icons::{duotone, layered, line};

mod player;
mod widget;

/// A single retained picture. The source type determines its available variants.
#[must_use = "call .show(ui) to render"]
pub struct Icon<I: 'static> {
    source: &'static I,
    key: Option<Key>,
    label: Option<String>,
    size: f32,
    style: Style,
}

#[derive(Clone, Copy, PartialEq)]
struct Style {
    color: Option<Color>,
    badge: Option<Color>,
    hover: Option<bool>,
    selected: bool,
    line: line::Variant,
    stroke: f64,
    layered: layered::Variant,
}

/// Play a Line, Duotone or Layered icon on hover. Defaults to 24 logical pixels.
pub fn icon<I>(source: &'static I) -> Icon<I> {
    Icon {
        source,
        key: None,
        label: None,
        size: 24.,
        style: Style {
            color: None,
            badge: None,
            hover: None,
            selected: false,
            line: line::Variant::Outline,
            stroke: line::REGULAR_WIDTH,
            layered: layered::Variant::Color,
        },
    }
}

impl<I> Icon<I> {
    plico::builder_setters! {
        /// Supply a business key for a dynamic collection.
        key(key: impl Hash) => key = Some(Key::of(key));
        /// Give the picture an accessible name. By default it is decorative.
        aria_label(label: impl Into<String>) => label = Some(label.into());
        /// Set the side in logical pixels. Layered shadows can extend past this box.
        square(side: f32) => size = if side.is_finite() && side > 0. { side } else { 24. };
        /// Tint the artwork, retaining its derived shades.
        color(color: Color) => style.color = Some(color);
        /// Override a corner badge or slash.
        badge_color(color: Color) => style.badge = Some(color);
        /// Give the parent control ownership of hover and pointer hits.
        /// Pass `ui.hover_within()` in a button or `false` for static artwork.
        hovered(hovered: bool) => style.hover = Some(hovered);
    }
}

impl Icon<line::Icon> {
    plico::builder_setters! {
        /// Choose outline, line duo, fill or solid tint.
        variant(variant: line::Variant) => style.line = variant;
        /// Width on the 24-unit grid. Defaults to 2.
        stroke_width(width: f64) => style.stroke = if width.is_finite() && width > 0. { width } else { line::REGULAR_WIDTH };
    }
}

impl Icon<layered::Icon> {
    /// Use the artwork's own semantic tone for a corner badge, if present.
    pub fn semantic_badge(self) -> Self {
        match self.source.tone() {
            Some([r, g, b]) => self.badge_color(Color::Literal(u32::from_be_bytes([0, r, g, b]))),
            None => self,
        }
    }

    plico::builder_setters! {
        /// Choose the color or soft palette.
        variant(variant: layered::Variant) => style.layered = variant;
        /// Transition between the two states of a toggleable icon, such as a bookmark.
        selected(selected: bool) => style.selected = selected;
    }
}
