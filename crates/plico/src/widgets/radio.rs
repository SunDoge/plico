//! Radio buttons and their group, ported from MyGO's `ui/base.go` and
//! `ui/widgets.go`.
use crate::prelude::*;
use crate::{ButtonBase, Layout, WidgetRole};

/// An unstyled radio button for custom content. The caller applies a
/// selection change when the returned button is activated.
pub fn radio_base<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: &'t str,
    selected: bool,
) -> ButtonBase<'u, 'e, 't> {
    button_base(cx, label)
        .semantic_role(WidgetRole::RadioButton)
        .selected(selected)
        .shrink(0.)
}

/// A radio button choosing the caller's value (MyGO `Radio`): a dot and a
/// label. The declaration site owns the choice on [`crate::Response::clicked`]
/// and passes whether this radio is the chosen one.
///
/// The button carries the radio-button role and its selected state. Inside a
/// [`radio_group`], the chosen radio is the group's one Tab stop and the arrow
/// keys, Home and End choose among the enabled radios.
///
/// ```text
/// radio_group(cx, |cx| {
///     for size in ["Small", "Medium", "Large"] {
///         if radio(cx, size, choice == size).clicked() {
///             choice = size;
///         }
///     }
/// });
/// ```
pub fn radio(cx: &mut UiContext, label: &str, selected: bool) -> crate::Response {
    let m = cx.theme().metrics;
    radio_base(cx, label, selected)
        .padding_x(m.space(1))
        .padding_y(m.space(1))
        .gap(m.space(2))
        .min_height(m.control_height)
        .align(Align::Center)
        .radius(m.radius as f32)
        .color(Color::Foreground)
        .children(|cx| {
            // MyGO's radio row has no hover fill; only the unselected rim
            // turns accent under the pointer.
            let theme = cx.theme();
            let border = if selected || cx.hovered() {
                Color::Accent
            } else {
                theme.blend(Color::Border, Color::Foreground, 0.25)
            };
            let _ = column(cx)
                .width(m.space(4) as f32)
                .height(m.space(4) as f32)
                .radius(m.space(2) as f32)
                .shrink(0.)
                .align(Align::Center)
                .justify(Justify::Center)
                .background(if selected {
                    Color::Accent
                } else {
                    Color::Panel
                })
                .border(1., border)
                .transition(m.interaction_ms)
                .children(|cx| {
                    let inner = m.space(2) as f32 * 0.75;
                    column(cx)
                        .width(inner)
                        .height(inner)
                        .radius(inner / 2.)
                        .background(Color::OnAccent)
                        .opacity(f32::from(selected))
                        .transition(m.interaction_ms)
                        .end();
                });
            let _ = text(cx, label).font_size(m.font_size);
        })
        .response
}

/// A column of [`radio`] buttons (MyGO `RadioGroup`) carrying the radio-group
/// role. The group is one Tab stop: Tab enters at the chosen radio (or the
/// first enabled radio), while either arrow axis wraps and chooses. Home and
/// End choose the first and last enabled radios.
pub fn radio_group(cx: &mut UiContext, content: impl FnOnce(&mut UiContext)) {
    radio_group_layout(cx).children(content);
}

/// A radio-group layout that can be named and styled before declaring children.
pub fn radio_group_layout<'u, 'e>(cx: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    let m = cx.theme().metrics;
    column(cx)
        .gap(m.space(1))
        .semantic_role(WidgetRole::RadioGroup)
        .focus_group(FocusAxis::BothRoving)
        .selection_follows_focus(true)
}
