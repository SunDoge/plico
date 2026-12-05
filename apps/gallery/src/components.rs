//! Application components use public context-first constructors, like any widget library.
use plico::widgets::{button, button_base, column, icon, row, text};
use plico::{Align, Color, Response, Style, SvgAsset, UiContext, component};

#[component]
#[rustfmt::skip]
pub fn project_tile(cx: &mut UiContext, name: &str, description: &str, selected: bool) -> Response {
    let m = cx.theme().metrics;
    let foreground = if selected { Color::Accent } else { Color::Foreground };
    let border = if selected { Color::Accent } else { Color::Border };
    (button_base(cx, name).width(0.).grow(1.).min_width(140.).min_height(104.).padding(m.space(4))
        .radius(m.radius as f32).align(Align::Start).selected(selected)
        .background(if selected { Color::Selection } else { Color::Panel }).border(1., border)
        .hover_background(Color::ControlHover).pressed_background(Color::ControlPressed).transition(m.interaction_ms)
    + |cx|
    {
        column(cx).width_percent(100.).min_width(0.).gap(m.space(3)) + |cx| {
            row(cx).width_percent(100.).min_width(0.).gap(m.spacing) + |cx| {
                icon(cx, &crate::icons::FOLDER).size(16., 16.)
                    .color(if selected { Color::Accent } else { Color::Muted });
                text(cx, name).width(0.).grow(1.).min_width(0.).ellipsis(true).style(|s| {
                    tile_label(s, m.font_size, foreground);
                    s.weight(650);
                });
            };
            text(cx, description).style(|s| tile_label(s, m.font_size, Color::Muted));
        };
    }).response
}

fn tile_label(style: &mut Style, font_size: u16, color: Color) {
    style.font_size(font_size).color(color);
}

/// An application component; SVG inherits the button's foreground color.
#[component]
pub fn icon_button(
    cx: &mut UiContext,
    label: &str,
    image: &SvgAsset,
    enabled: bool,
    primary: bool,
) -> Response {
    button(cx)
        .icon(image)
        .text(label)
        .disabled(!enabled)
        .when(primary, |control| control.primary())
        .response()
}
