//! Circular identity image with a palette and initials derived from its name.

use std::{borrow::Cow, hash::Hash};

use plico::{
    ImageAsset,
    avatar_appearance::{avatar_color, avatar_initials},
};

use crate::{
    BuilderExt,
    style::Color,
    ui::Ui,
    widgets::{column, image, text},
};

// Keep the image decoder reachable only through Avatar::image.
type DrawPhoto = fn(&mut Ui<'_>, &ImageAsset, f32);

#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(name)]
pub struct Avatar<'a> {
    key: Option<crate::Key>,
    name: Cow<'a, str>,
    image: Option<(&'a ImageAsset, DrawPhoto)>,
    tooltip: Option<Cow<'a, str>>,
    size: Option<f32>,
    background: Option<Color>,
    #[initial(Color::Literal(0xffffff))]
    foreground: Color,
}

impl<'a> Avatar<'a> {
    plico::builder_setters! {
        key(key: impl Hash) => key = Some(crate::Key::of(key));
        size(size: f32) => size = Some(size);
    }

    /// Override the fallback initials and their background.
    pub fn colors(mut self, background: Color, foreground: Color) -> Self {
        self.background = Some(background);
        self.foreground = foreground;
        self
    }

    plico::builder_setters! {
        image(asset: &'a ImageAsset) => image = Some((asset, |ui, asset, size| {
            image(asset).cover(true).size(size, size).show(ui);
        }));
        tooltip(message: impl Into<Cow<'a, str>>) => tooltip = Some(message.into());
    }

    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) {
        let size = self.size.filter(|size| size.is_finite())
            .unwrap_or_else(|| f32::from(ui.theme().metrics.font_size) * 2.25).max(0.);
        column().circle(size).clip(true).center().image_label(self.name.as_ref())
            .when_some(self.key, |frame, key| frame.with_key(key)).when_some(self.tooltip, |frame, message| {
            frame.tooltip(message.into_owned())
        }).when(self.image.is_none(), |frame| {
            frame.background(self.background.unwrap_or_else(|| avatar_color(&self.name)))
        }).show(ui, |ui| {
            if let Some((asset, draw)) = self.image {
                draw(ui, asset, size);
            } else {
                text(avatar_initials(&self.name)).font_size(size * 0.4).weight(600).color(self.foreground)
                    .semantic_hidden().show(ui);
            }
        });
    }
}

leaf_component!(Avatar<'_> => ());

/// A circular image or initials with an accessible name.
pub fn avatar<'a>(name: impl Into<Cow<'a, str>>) -> Avatar<'a> {
    Avatar::with_defaults(name.into())
}
