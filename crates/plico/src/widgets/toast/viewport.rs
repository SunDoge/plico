use super::*;
use crate::{
    Align, Justify, Layout, UiContext,
    widgets::{button, button_base, column, row, text},
};
/// Show `host`'s toasts near the bottom of the window and expire those whose
/// time is over. Declare once in the view, wherever; the frame clock drives
/// the countdown, and the pointer resting on a toast holds its time (MyGO
/// toastTime semantics). Returns whether any toast still shows; animation
/// frames drive presence animations; a deadline wakes settled toasts at expiry.
/// Closed toasts stop accepting input immediately; their pixels remain until
/// fade/slide-out completes. Theme `interaction_ms = 0` disables the tween.
pub fn toast_viewport(cx: &mut UiContext, host: &mut ToastHost) -> bool {
    viewport(
        cx,
        host,
        false,
        |v| v.gap(8.).padding(16.).align(Align::End),
        |card| {
            card.gap(4.)
                .padding_y(10.)
                .padding_x(14.)
                .radius(10.)
                .background(Color::Panel)
                .border(1., Color::Border)
                .width_percent(100.)
                .max_width(360.)
        },
        themed_face,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastEvent {
    None,
    Close,
    Action,
}

/// Elapsed and remaining active display time. Sticky toasts have no deadline.
#[derive(Debug, Clone, Copy)]
pub struct ToastTiming {
    pub age: Duration,
    pub left: Option<Duration>,
    pub paused: bool,
}

/// Style the window portal and its status cards. Return the event produced by
/// the card's controls; the host owns dismissal, callbacks and presence.
pub fn toast_viewport_base(
    cx: &mut UiContext,
    host: &mut ToastHost,
    viewport_style: impl for<'u, 'e> FnOnce(Layout<'u, 'e>) -> Layout<'u, 'e>,
    card_style: impl for<'u, 'e> FnMut(Layout<'u, 'e>) -> Layout<'u, 'e>,
    face: impl FnMut(&mut UiContext, &Toast, ToastTiming) -> ToastEvent,
) -> bool {
    viewport(cx, host, true, viewport_style, card_style, face)
}

fn viewport(
    cx: &mut UiContext,
    host: &mut ToastHost,
    keep: bool,
    viewport_style: impl for<'u, 'e> FnOnce(Layout<'u, 'e>) -> Layout<'u, 'e>,
    mut card_style: impl for<'u, 'e> FnMut(Layout<'u, 'e>) -> Layout<'u, 'e>,
    mut face: impl FnMut(&mut UiContext, &Toast, ToastTiming) -> ToastEvent,
) -> bool {
    for message in host.announcements.drain(..) {
        cx.announce(&message);
    }
    // Like modals, a toast viewport is a window portal, not a percentage-height
    // child of whichever (possibly auto-sized or clipped) page called it.
    let key = cx.engine.auto_key(cx.parent);
    let mut hash = crate::macro_support::StableHasher::new();
    hash.write(b"plico.toast.viewport");
    hash.write_u64(cx.scope);
    hash.write_u64(crate::macro_support::key_seed(key));
    let mut ancestor = cx.parent;
    while ancestor != cx.engine.root {
        let identity = cx.engine.nodes.get(ancestor).unwrap().identity;
        hash.write_u64(crate::macro_support::key_seed(identity.key));
        hash.write_u64(identity.scope);
        ancestor = identity.parent;
    }
    let mut portal = UiContext {
        parent: cx.engine.root,
        scope: hash.finish(),
        next_hook: 0,
        inherited: cx.inherited,
        localizer: cx.localizer,
        mobile_look: cx.mobile_look,
        in_button: false,
        button_context: crate::ui::ButtonContext::Ordinary,
        menu_columns: Default::default(),
        accordion_items: false,
        accordion_index: 0,
        form_columns: None,
        validation_field: None,
        engine: &mut *cx.engine,
    };
    let cx = &mut portal;
    let now = cx.now();
    host.last_tick = Some(now);
    let metrics = cx.theme().metrics;
    host.motion_duration = Duration::from_millis(u64::from(metrics.interaction_ms));
    for entry in host.entries.iter_mut().chain(&mut host.exiting) {
        if let Some(motion) = &mut entry.motion {
            motion.start.get_or_insert(now);
            if host.motion_duration.is_zero() {
                motion.duration = Duration::ZERO;
            }
        }
    }
    host.exiting.retain(|entry| {
        entry
            .motion
            .as_ref()
            .is_some_and(|motion| motion.active(now))
    });
    let hidden = host.entries.len().saturating_sub(3);
    for entry in &mut host.entries[..hidden] {
        entry.motion = None;
    }
    let mut expired = Vec::new();
    for entry in &mut host.entries {
        let gap = entry
            .counted_at
            .replace(now)
            .map_or(Duration::ZERO, |before| now.saturating_sub(before));
        if !host.held {
            entry.shown = entry.shown.saturating_add(gap);
        }
        if entry.toast.life().is_some_and(|life| entry.shown >= life) {
            expired.push(entry.toast.id.clone());
        }
    }
    for id in expired {
        host.close_at(&id, Some(now));
    }
    let hidden = host.entries.len().saturating_sub(3);
    for entry in &mut host.entries[hidden..] {
        entry.motion.get_or_insert(ToastMotion {
            from: 0.,
            to: 1.,
            start: Some(now),
            duration: host.motion_duration,
        });
    }
    if !keep && host.entries.is_empty() && host.exiting.is_empty() {
        host.held = false;
        return false;
    }
    let mut close_ids = Vec::new();
    let mut action_ids = Vec::new();
    let mut held_now = false;
    viewport_style(
        column(cx)
            .position(crate::Position::Absolute)
            .inset(0.)
            .width_percent(100.)
            .height_percent(100.)
            .justify(Justify::End),
    )
    .children(|cx| {
        let mut showing: Vec<_> = host.entries[hidden..]
            .iter()
            .map(|entry| (entry, false))
            .chain(host.exiting.iter().map(|entry| (entry, true)))
            .collect();
        showing.sort_by_key(|(entry, _)| entry.key);
        for (entry, exiting) in showing {
            let toast = &entry.toast;
            let value = entry.motion.as_ref().map_or(1., |motion| motion.value(now));
            let card = card_style(column(cx))
                .dismiss_on_focused_escape()
                .key(entry.key)
                .semantic_role(crate::WidgetRole::Status)
                .opacity(value)
                .translate(0., 16. * (1. - value))
                .disabled(exiting || value <= 0.)
                .semantic_hidden(exiting)
                .children(|cx| {
                    if !exiting {
                        let hovered = cx.hovered_within();
                        held_now |= cx.window_active()
                            && (hovered || cx.engine.focused_within_entity(cx.parent).is_some());
                    }
                    let event = face(
                        cx,
                        toast,
                        ToastTiming {
                            age: entry.shown,
                            left: toast.life().map(|life| life.saturating_sub(entry.shown)),
                            paused: host.held,
                        },
                    );
                    if !exiting {
                        match event {
                            ToastEvent::Close => close_ids.push(toast.id.clone()),
                            ToastEvent::Action => action_ids.push(toast.id.clone()),
                            ToastEvent::None => {}
                        }
                    }
                });
            if !exiting && card.response.clicked() {
                close_ids.push(toast.id.clone());
            }
        }
    });
    if host.held != held_now || !action_ids.is_empty() || !close_ids.is_empty() {
        cx.request_rebuild();
    }
    host.held = held_now;
    for id in action_ids {
        if let Some(entry) = host.entries.iter_mut().find(|entry| entry.toast.id == id)
            && let Some(action) = entry.toast.on_action.take()
        {
            action();
        }
        host.close_at(&id, Some(now));
    }
    for id in close_ids {
        host.close_at(&id, Some(now));
    }
    let visible = &host.entries[host.entries.len().saturating_sub(3)..];
    if !host.held {
        // MyGO schedules the next expiration rather than drawing every frame
        // while a settled toast merely waits for its lifetime to elapse.
        if let Some(left) = host
            .entries
            .iter()
            .filter_map(|entry| {
                entry
                    .toast
                    .life()
                    .map(|life| life.saturating_sub(entry.shown))
            })
            .min()
        {
            cx.request_rebuild_at(now.saturating_add(left));
        }
    }
    if visible.iter().any(|entry| {
        entry
            .motion
            .as_ref()
            .is_some_and(|motion| motion.active(now))
    }) || !host.exiting.is_empty()
    {
        cx.request_animation_frame();
    }
    !host.entries.is_empty() || !host.exiting.is_empty()
}

fn themed_face(cx: &mut UiContext, toast: &Toast, _: ToastTiming) -> ToastEvent {
    let metrics = cx.theme().metrics;
    let mut event = ToastEvent::None;
    row(cx).gap(8.).align(Align::Center).children(|cx| {
        column(cx)
            .width(3.)
            .height(if toast.description.is_some() {
                32.
            } else {
                16.
            })
            .background(toast.kind.accent());
        column(cx).gap(2.).grow(1.).children(|cx| {
            text(cx, toast.title.as_str())
                .font_size(metrics.font_size)
                .weight(600);
            if let Some(description) = &toast.description {
                text(cx, description.as_str())
                    .font_size(metrics.font_size - 1)
                    .color(Color::Muted);
            }
        });
        if let Some(label) = &toast.action
            && button(cx).text(label.as_str()).clicked()
        {
            event = ToastEvent::Action;
        }
        if button_base(cx, "Close toast")
            .width(22.)
            .height(22.)
            .radius(6.)
            .hover_background(Color::Control)
            .children(|cx| {
                text(cx, "×").font_size(14).color(Color::Muted);
            })
            .response
            .clicked()
        {
            event = ToastEvent::Close;
        }
    });
    event
}
