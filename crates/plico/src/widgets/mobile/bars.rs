//! Top and bottom navigation bars from MyGO ui/mobile/bars.go (MIT).
use super::Look;
use crate::{Position, SvgAsset, WidgetRole, prelude::*};

#[derive(Clone, Copy, Default)]
pub struct TopBarOptions {
    pub look: Look,
    pub large: bool,
    pub background: Option<Color>,
}

/// Screen title with slots for navigation and actions at the two ends.
#[component]
#[rustfmt::skip]
pub fn top_bar(
    cx: &mut UiContext,
    title: &str,
    options: TopBarOptions,
    leading: impl FnOnce(&mut UiContext),
    trailing: impl FnOnce(&mut UiContext),
) {
    let apple = options.look.resolve(cx) == Look::Cupertino;
    column(cx).width_percent(100.).shrink(0.).background(options.background.unwrap_or(Color::Surface))
        .semantic_role(WidgetRole::Group) + |cx|
    {
        row(cx).height(if apple { 44. } else { 56. }).align(Align::Center).padding_x(4).gap(4) + |cx| {
            row(cx).align(Align::Center).min_width(48.).children(leading);
            row(cx).grow(1.).flex_basis(0.).min_width(0.).align(Align::Center)
                .justify(if apple { Justify::Center } else { Justify::Start }) + |cx|
            {
                if !options.large {
                    text(cx, title).font_size(if apple { 17 } else { 22 }).weight(600).ellipsis(true)
                        .aria_heading(1);
                }
            };
            row(cx).align(Align::Center).justify(Justify::End).min_width(48.).children(trailing);
        };
        if options.large {
            text(cx, title).font_size(34).weight(700).padding_x(16).padding_bottom(8).aria_heading(1);
        }
    };
}

pub struct Destination<'a> {
    pub label: &'a str,
    pub icon: Option<&'a SvgAsset>,
    pub badge: &'a str,
}

#[derive(Clone, Copy, Default)]
pub struct BottomBarOptions<'a> {
    /// Accessible name for this destination group.
    pub label: Option<&'a str>,
    pub look: Look,
    /// Bottom safe-area inset supplied by the host, in logical pixels.
    pub bottom_inset: f32,
}

/// Draw a destination strip extending into the bottom safe area. Returns true on selection.
#[component]
#[rustfmt::skip]
pub fn bottom_bar(
    cx: &mut UiContext,
    selected: &mut usize,
    destinations: &[Destination<'_>],
    options: BottomBarOptions<'_>,
) -> bool {
    let bottom = options.bottom_inset.max(0.);
    if bottom > 120. {
        return false;
    }
    let apple = options.look.resolve(cx) == Look::Cupertino;
    tabs_base(cx, selected, destinations.len()).list(|bar| {
        let bar = bar.width_percent(100.).background(Color::Panel).padding_bottom(bottom).margin_bottom(-bottom);
        if let Some(label) = options.label { bar.semantic_label(label) } else { bar }
    }).children(|cx, tabs| {
        for (index, item) in destinations.iter().enumerate() {
            let selected = index == tabs.selected();
            let color = if selected { Color::Accent } else { Color::Muted };
            let indicator = !apple && selected;
            tabs.tab(cx, index, item.label).style(|tab| {
                tab.flex_direction(FlexDirection::Column).grow(1.).flex_basis(0.).min_width(0.)
                    .height(if apple { 49. } else { 80. }).align(Align::Center).justify(Justify::Center).gap(2)
            }).children(|cx| {
                let holder = column(cx).align(Align::Center).justify(Justify::Center)
                    .position(Position::Relative);
                let holder = if indicator {
                    holder.width(56.).height(32.).radius(16.).background(Color::Accent).background_alpha(0.18)
                } else {
                    holder.width(28.).height(24.)
                };
                holder.children(|cx| {
                    if let Some(asset) = item.icon {
                        icon(cx, asset).size(24., 24.).color(color);
                    }
                    if !item.badge.is_empty() {
                        text(cx, item.badge).position(Position::Absolute).inset_top(-2.).inset_right(-6.)
                            .font_size(10).padding_x(4).radius(8.).background(Color::Danger)
                            .color(Color::Literal(0xffffff));
                    }
                });
                text(cx, item.label).font_size(if apple { 10 } else { 12 }).color(color).no_wrap();
            });
        }
    })
}

/// A 56-point floating action with platform-specific shape and touch feedback.
#[component]
pub fn floating_button(
    cx: &mut UiContext,
    label: &str,
    asset: Option<&SvgAsset>,
    look: Look,
) -> bool {
    let look = look.resolve(cx);
    let button = button_base(cx, label)
        .width(56.)
        .height(56.)
        .shrink(0.)
        .radius(if look == Look::Material { 16. } else { 28. })
        .clip(true)
        .align(Align::Center)
        .justify(Justify::Center)
        .background(Color::Accent)
        .shadow(crate::BoxShadow {
            offset_x: 0.,
            offset_y: 3.,
            blur: 8.,
            spread: 0.,
            opacity: 0.3,
            color: Color::Literal(0),
        });
    let button = if look == Look::Cupertino {
        button.pressed_background(Color::ControlPressed)
    } else {
        button
    };
    button
        .children(|cx| {
            if let Some(asset) = asset {
                icon(cx, asset).size(24., 24.).color(Color::OnAccent);
            }
            if look == Look::Material {
                super::ink(cx);
            }
        })
        .clicked()
}
