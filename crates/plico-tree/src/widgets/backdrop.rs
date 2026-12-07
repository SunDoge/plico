//! Scene-backed uniform and progressive blur.

use plico::materials::{BackdropBlur, ScrollEdgeSide};

use crate::{BoxStyle, Ui, impl_box_style_methods, widgets::shader};

#[must_use = "call .show(ui) to draw the backdrop"]
pub struct Backdrop {
    options: BackdropBlur,
    edge: Option<ScrollEdgeSide>,
    style: BoxStyle,
}

impl Backdrop {
    impl_box_style_methods!(style);

    /// Draw over earlier siblings. Declare sharp foreground content after the backdrop.
    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> Result<(), String> {
        let (asset, values) = self.options.shader_surface(ui.theme(), self.edge);
        shader(&asset)
            .box_style(self.style)
            .values(&values)
            .show(ui)
    }
}

pub fn backdrop_blur(options: BackdropBlur) -> Backdrop {
    Backdrop {
        options,
        edge: None,
        style: BoxStyle {
            clip: true,
            ..BoxStyle::default()
        },
    }
}

/// Blur is strongest on `side` and falls off toward the opposite edge.
pub fn scroll_edge(side: ScrollEdgeSide, options: BackdropBlur) -> Backdrop {
    Backdrop {
        edge: Some(side),
        ..backdrop_blur(options)
    }
}
