//! The themed in-window menu surface and submenu from MyGO ui/popovermenu.go (2b2ff53d, MIT).
use crate::{Style, prelude::*};

/// The surface shared by themed context menus, menu buttons and nested menus.
pub fn menu_panel_style(theme: Theme) -> Style {
    let m = theme.metrics;
    Style {
        min_width: Some(f32::from(m.space(45))),
        padding: f32::from(m.spacing),
        radius: f32::from(m.radius) + 2.,
        background: Some(Color::Surface),
        border_width: 1.,
        border_color: Color::Border,
        scroll_y: true,
        shadow: Some(crate::BoxShadow {
            offset_x: 0.,
            offset_y: 6.,
            blur: 20.,
            spread: 0.,
            color: Color::Literal(0),
            opacity: 0.18,
        }),
        ..Default::default()
    }
}

/// A themed command row opening a child menu by pointer or directional key.
/// Its declaration owns the open state; its children can include further submenus.
#[component]
#[rustfmt::skip]
pub fn submenu(cx: &mut UiContext, label: &str, children: impl FnOnce(&mut UiContext)) {
    let source = cx.state(PopoverState::default);
    let mut open = source.get();
    let m = cx.theme().metrics;
    let panel = menu_panel_style(cx.theme());
    let rtl = cx.inherited.layout.direction == Direction::Rtl;
    submenu_base(cx, &mut open, label).trigger_style(Style {
        width_percent: Some(100.),
        ..Default::default()
    }).panel_style(panel).children(
        |cx, expanded| {
            let highlighted = cx.is_focused() || cx.hovered();
            let face = row(cx).width_percent(100.).align(Align::Center).gap(m.space(2)).padding_x(m.space(2))
                .padding_y(f32::from(m.spacing) * 1.5).radius(f32::from(m.radius));
            let face = if expanded {
                face.background(Color::ControlHover)
            } else if highlighted { face.background(Color::Accent) } else { face };
            let ink = if highlighted && !expanded { Color::OnAccent } else { Color::Foreground };
            face + |cx| {
                if cx.menu_columns.marks {
                    super::MenuColumns::spacer(cx, f32::from(m.space(4)));
                }
                if cx.menu_columns.icons {
                    super::MenuColumns::spacer(cx, 16.);
                }
                text(cx, label).grow(1.).min_width(0.).ellipsis(true).color(ink).semantic_hidden();
                icon(cx, &crate::icons::CHEVRON_RIGHT).size(12., 12.).color(ink)
                    .rotate(if rtl { 180. } else { 0. });
            };
        },
        children,
    );
    source.set(open);
}
