//! Common Gallery page styles. Keep mounting and identity at the call site.
use plico_tree::{
    prelude::*,
    widgets::{Scroll, Text},
};
use std::borrow::Cow;

pub(super) fn scroll() -> Scroll {
    plico_tree::widgets::scroll()
        .width_full()
        .height(0.)
        .min_height(0.)
        .grow(1.)
}

pub(super) fn title<'a>(value: impl Into<Cow<'a, str>>) -> Text<'a> {
    text(value).font_size(28.).weight(700)
}

pub(super) fn caption<'a>(value: impl Into<Cow<'a, str>>) -> Text<'a> {
    text(value).font_size(12.).color(Color::Muted)
}

pub(super) fn fine_print<'a>(value: impl Into<Cow<'a, str>>) -> Text<'a> {
    text(value).font_size(11.).color(Color::Muted)
}
