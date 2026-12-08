//! Reusable media presentation; loading and account state belong to the host.
use super::{column, image, text};
use crate::avatar_appearance::{avatar_color, avatar_initials};
use crate::{Align, Color, ImageAsset, ImplicitKey, Justify, Key, Layout, UiContext, WidgetRole};

/// A circular image with an explicit text fallback. Loading stays outside the widget.
pub struct Avatar<'u, 'e> {
    layout: Option<Layout<'u, 'e>>,
    image: Option<&'u ImageAsset>,
    fallback: Option<&'u str>,
    name: Option<&'u str>,
    size: f32,
    font_size: Option<u16>,
    color: Color,
    custom_background: bool,
}
/// A circular photo or initials. Use `.name()` to label it and generate initials.
pub fn avatar<'u, 'e>(cx: &'u mut UiContext<'e>) -> Avatar<'u, 'e> {
    let font_size = cx.theme().metrics.font_size;
    Avatar {
        layout: Some(
            column(cx)
                .clip(true)
                .shrink(0.)
                .align(Align::Center)
                .justify(Justify::Center),
        ),
        image: None,
        fallback: None,
        name: None,
        size: font_size as f32 * 2.25,
        font_size: None,
        color: Color::Literal(0xffffff),
        custom_background: false,
    }
}
impl<'u> Avatar<'u, '_> {
    pub fn image(mut self, image: impl Into<Option<&'u ImageAsset>>) -> Self {
        self.image = image.into();
        self
    }
    /// Name the image and derive its initials and stable background from the full name.
    pub fn name(mut self, value: &'u str) -> Self {
        self.name = Some(value);
        self
    }
    /// Show a tooltip over the image or its initials without adding a wrapper.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.layout = self.layout.take().map(|layout| layout.tooltip(text));
        self
    }
    /// Override the visible initials, including when a name is supplied.
    pub fn fallback(mut self, value: &'u str) -> Self {
        self.fallback = Some(value);
        self
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    pub fn font_size(mut self, size: u16) -> Self {
        self.font_size = Some(size);
        self
    }
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
    pub fn background(mut self, color: Color) -> Self {
        self.custom_background = true;
        self.layout = self.layout.take().map(|layout| layout.background(color));
        self
    }
}
impl ImplicitKey for Avatar<'_, '_> {
    fn key_of(&self) -> Key {
        self.layout.as_ref().unwrap().key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.take().map(|layout| layout.set_key(key));
        self
    }
}
impl Drop for Avatar<'_, '_> {
    fn drop(&mut self) {
        let mut layout = self.layout.take().unwrap();
        if let Some(name) = self.name {
            layout = layout.semantic_role(WidgetRole::Image).semantic_label(name);
        }
        let layout = if self.image.is_none() && !self.custom_background {
            layout.background(avatar_color(
                self.name.or(self.fallback).unwrap_or_default(),
            ))
        } else {
            layout
        };
        layout
            .width(self.size)
            .height(self.size)
            .radius(self.size / 2.)
            .children(|cx| {
                if let Some(asset) = self.image {
                    image(cx, asset)
                        .semantic_hidden(self.name.is_some())
                        .cover()
                        .size(self.size, self.size);
                } else {
                    let initials;
                    let label = match self.fallback {
                        Some(label) => label,
                        None => {
                            initials = avatar_initials(self.name.unwrap_or_default());
                            &initials
                        }
                    };
                    let label = text(cx, label);
                    let label = if self.name.is_some() {
                        label.semantic_hidden()
                    } else {
                        label
                    };
                    label
                        .font_size(self.font_size.unwrap_or((self.size * 0.4).round() as u16))
                        .weight(600)
                        .color(self.color)
                        .ellipsis(true);
                }
            });
    }
}
