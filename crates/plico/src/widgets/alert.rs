//! A modal alert ported from MyGO's `ui/feedback.go` (`AlertDialog`).
use crate::WidgetRole;
use crate::prelude::*;

/// The value [`alert_dialog`] returns in the frame Escape closes the alert.
pub const ALERT_DISMISSED: i32 = -2;

/// A modal alert while `state` is open (MyGO `AlertDialog`): the title, the
/// message, and the `buttons`, the last of which is the default in the accent
/// color. It returns the index of the button clicked in the frame it closes
/// the alert, [`ALERT_DISMISSED`] in the frame Escape closes it, and -1
/// otherwise. A click outside does nothing.
///
/// The panel is named by its title and described by its message. The last
/// button receives focus on opening, so Enter activates the default action.
///
////// ```text
/// match alert_dialog(cx, &mut asking, "Delete \u{201c}Notes\u{201d}?", "You can't undo this.", &["Cancel", "Delete"]) {
///     1 => delete(),
///     ALERT_DISMISSED => asking.open(),
///     _ => {}
/// }
/// ```
///
/// React to the index in the declaration pass that returns it. A settlement
/// pass can run again after the alert closes, sees the closed state and
/// returns -1, so a value stored for later observation is not reliable. If an
/// alert must be answered, reopen its state when [`ALERT_DISMISSED`] comes
/// back.
pub fn alert_dialog(
    cx: &mut UiContext,
    state: &mut ModalState,
    title: &str,
    message: &str,
    buttons: &[&str],
) -> i32 {
    if !state.is_open() {
        return -1;
    }
    let m = cx.theme().metrics;
    let room = (cx.viewport_width() - f32::from(m.space(10))).max(0.);
    let panel = crate::Style {
        min_width: Some(f32::from(m.space(75)).min(room)),
        max_width: Some(room),
        padding: f32::from(m.space(5)),
        gap: f32::from(m.space(3)),
        radius: f32::from(m.spacing) * 2.5,
        background: Some(Color::Surface),
        scroll_y: true,
        font_size: m.font_size,
        layout: crate::LayoutStyle {
            direction: cx.inherited.layout.direction,
            ..Default::default()
        },
        shadow: Some(crate::BoxShadow {
            offset_x: 0.,
            offset_y: 10.,
            blur: 30.,
            spread: 0.,
            color: Color::Literal(0),
            opacity: 0.3,
        }),
        ..Default::default()
    };
    let mut chosen = None;
    let response = modal(cx, state)
        .title(title)
        .dismiss_on_backdrop(false)
        .panel_role(WidgetRole::AlertDialog)
        .bare()
        .panel_style(panel)
        .backdrop_style(crate::Style {
            background: Some(Color::Literal(0)),
            opacity: 0.4,
            ..Default::default()
        })
        .children(|cx| {
            let _ = text(cx, title)
                .width(0.)
                .min_width(percent(100.))
                .font_size(m.font_size + 1)
                .weight(700);
            if !message.is_empty() {
                let (source, ()) = cx.capture_element(|cx| {
                    text(cx, message)
                        .width(0.)
                        .min_width(percent(100.))
                        .font_size(m.font_size)
                        .color(Color::Muted);
                });
                cx.described_by(cx.parent, source);
            }
            let _ = row(cx)
                .justify(Justify::End)
                .gap(m.space(2))
                .wrap(true)
                .margin_top(m.space(2))
                .children(|cx| {
                    for (index, label) in buttons.iter().enumerate() {
                        let mut button = button(cx).text(*label).max_width(percent(100.));
                        if index + 1 == buttons.len() {
                            button = button.primary().autofocus(true);
                        }
                        if button.clicked() {
                            chosen = Some(i32::try_from(index).unwrap_or(i32::MAX));
                            cx.close_modal();
                        }
                    }
                });
        });
    if let Some(index) = chosen {
        return index;
    }
    if response.dismissed() {
        ALERT_DISMISSED
    } else {
        -1
    }
}
