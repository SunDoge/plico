use nsh_core::{
    element::{AdaptiveColor, Interactive, LayoutDirection, Styled},
    geometry::{Length, px, relative},
};
use plico::{Align, Color, Justify, Position, Theme};
use plico_tree::style::BoxStyle;

pub(super) fn color(theme: Theme, color: Color) -> AdaptiveColor {
    let rgba = theme.resolve_rgba(color);
    let rgb = rgba >> 8;
    AdaptiveColor::rgb(rgb, rgb).opacity((rgba & 0xff) as f32 / 255.)
}

pub(super) fn apply<E: Styled + Interactive>(mut element: E, style: &BoxStyle, theme: Theme) -> E {
    let dim = |value| match value {
        plico::Length::Auto => Length::Auto,
        plico::Length::Px(value) => px(value).into(),
        plico::Length::Percent(value) => relative(value / 100.).into(),
    };
    element = element
        .w(dim(style.width))
        .h(dim(style.height))
        .min_w(dim(style.min_width))
        .min_h(dim(style.min_height))
        .max_w(dim(style.max_width))
        .max_h(dim(style.max_height))
        .flex_grow(style.grow)
        .flex_shrink(style.shrink)
        .gap(px(style.gap))
        .pt(px(style.padding.top))
        .pr(px(style.padding.right))
        .pb(px(style.padding.bottom))
        .pl(px(style.padding.left))
        .mt(dim(style.margin.top))
        .mr(dim(style.margin.right))
        .mb(dim(style.margin.bottom))
        .ml(dim(style.margin.left))
        .opacity(style.opacity)
        .rounded(px(style.radius))
        .border(px(style.border_width))
        .disabled(style.disabled)
        .direction(match style.direction {
            plico::Direction::Ltr => LayoutDirection::Ltr,
            plico::Direction::Rtl => LayoutDirection::Rtl,
        });
    if let Some(border) = style.border_color {
        element = element.border_color(color(theme, border));
    }
    if let Some(background) = style.background {
        element = element.bg(color(theme, background));
    }
    if let Some(background) = style.hover_background {
        element = element.hover(move |style| style.bg(color(theme, background)));
    }
    if let Some(background) = style.pressed_background {
        element = element.active(move |style| style.bg(color(theme, background)));
    }
    if style.wrap {
        element = element.flex_wrap();
    }
    if style.clip {
        element = element.overflow_hidden();
    }
    if style.position == Position::Absolute {
        element = element
            .absolute()
            .left(dim(style.inset_left))
            .right(dim(style.inset_right))
            .top(dim(style.inset_top));
    }
    element = match style.align {
        Some(Align::Start) => element.items_start(),
        Some(Align::Center) => element.items_center(),
        Some(Align::End) => element.items_end(),
        Some(Align::Stretch) => element.items_stretch(),
        Some(Align::Baseline) => element.items_baseline(),
        None => element,
    };
    match style.justify {
        Some(Justify::Start) => element.justify_start(),
        Some(Justify::Center) => element.justify_center(),
        Some(Justify::End) => element.justify_end(),
        Some(Justify::SpaceBetween) => element.justify_between(),
        Some(Justify::SpaceAround) => element.justify_around(),
        Some(Justify::SpaceEvenly) => element.justify_evenly(),
        Some(Justify::Stretch) | None => element,
    }
}
