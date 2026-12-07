//! Circular identity image with a palette and initials derived from its name.

use std::{borrow::Cow, hash::Hash};

use plico::{
    ImageAsset,
    avatar_appearance::{avatar_color, avatar_initials},
};

use crate::{
    style::{Align, Color, Justify},
    ui::Ui,
    widgets::{column, image, text},
};

#[must_use = "call .show(ui) to render"]
pub struct Avatar<'a> {
    key: Option<crate::Key>,
    name: Cow<'a, str>,
    image: Option<&'a ImageAsset>,
    tooltip: Option<Cow<'a, str>>,
    size: Option<f32>,
    background: Option<Color>,
    foreground: Color,
}

impl<'a> Avatar<'a> {
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(crate::Key::of(key));
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Override the fallback initials and their background.
    pub fn colors(mut self, background: Color, foreground: Color) -> Self {
        self.background = Some(background);
        self.foreground = foreground;
        self
    }

    pub fn image(mut self, asset: &'a ImageAsset) -> Self {
        self.image = Some(asset);
        self
    }

    pub fn tooltip(mut self, message: impl Into<Cow<'a, str>>) -> Self {
        self.tooltip = Some(message.into());
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) {
        let size = self
            .size
            .filter(|size| size.is_finite())
            .unwrap_or_else(|| f32::from(ui.theme().metrics.font_size) * 2.25)
            .max(0.);
        let mut frame = column()
            .size(size, size)
            .radius(size * 0.5)
            .clip(true)
            .shrink(0.)
            .align(Align::Center)
            .justify(Justify::Center)
            .image_label(self.name.as_ref());
        if let Some(key) = self.key {
            frame = frame.with_key(key);
        }
        if let Some(message) = self.tooltip {
            frame = frame.tooltip(message.into_owned());
        }
        if self.image.is_none() {
            frame = frame.background(self.background.unwrap_or_else(|| avatar_color(&self.name)));
        }
        frame.show(ui, |ui| {
            if let Some(asset) = self.image {
                image(asset).cover(true).size(size, size).show(ui);
            } else {
                text(avatar_initials(&self.name))
                    .font_size(size * 0.4)
                    .weight(600)
                    .color(self.foreground)
                    .semantic_hidden()
                    .show(ui);
            }
        });
    }
}

/// A circular image or initials with an accessible name.
pub fn avatar<'a>(name: impl Into<Cow<'a, str>>) -> Avatar<'a> {
    Avatar {
        key: None,
        name: name.into(),
        image: None,
        tooltip: None,
        size: None,
        background: None,
        foreground: Color::Literal(0xffffff),
    }
}
