//! A date field with a calendar popover, ported from MyGO's `ui/dateinput.go`
//! and the date half of its date/time pair.
use crate::prelude::*;
use crate::{CalendarDate, CalendarState, PopoverState, WeekStart};

/// The field's remembered calendar state per declaration. It is transient:
/// an open month or a highlighted day never enters checkpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DateEntry {
    cursor: CalendarDate,
    last: CalendarDate,
}

/// Show a regional numeric date and open a calendar below the field.
/// Navigate the calendar without changing the bound date, or confirm a day
/// to update it and close the popup. This entry point uses the regional week
/// start. Use [`date_input_with`] to supply it explicitly.
#[track_caller]
pub fn date_input<'s>(
    cx: &mut UiContext,
    label: &'s str,
    date: &mut CalendarDate,
    state: &'s mut PopoverState,
) -> bool {
    date_input_with(cx, label, cx.localizer().week_start(), date, state)
}

/// [`date_input`] with an explicit first day of the week.
#[track_caller]
pub fn date_input_with<'s>(
    cx: &mut UiContext,
    label: &'s str,
    week_start: WeekStart,
    date: &mut CalendarDate,
    state: &'s mut PopoverState,
) -> bool {
    picker(cx, label, None, week_start, date, state)
}

/// A compact date button with an application-formatted caption and a stable
/// accessible label. Browsing preserves the value; picking a new day closes it.
#[track_caller]
pub fn date_picker_button(
    cx: &mut UiContext,
    label: &str,
    caption: &str,
    date: &mut CalendarDate,
    state: &mut PopoverState,
) -> bool {
    picker(
        cx,
        label,
        Some(caption),
        cx.localizer().week_start(),
        date,
        state,
    )
}

#[track_caller]
fn picker(
    cx: &mut UiContext,
    label: &str,
    caption: Option<&str>,
    week_start: WeekStart,
    date: &mut CalendarDate,
    state: &mut PopoverState,
) -> bool {
    let before = *date;
    let local = cx.state(|| DateEntry {
        cursor: *date,
        last: *date,
    });
    let entry = local.get();
    let mut cursor = if entry.last == *date {
        entry.cursor
    } else {
        *date
    };
    let shown = cx.localizer().short_date(*date);
    let m = cx.theme().metrics;
    let key = cx.engine.auto_key(cx.parent);
    let anchor = cx.anchor_token(key);
    let trigger = button(cx)
        .key(key)
        .popup_trigger(anchor, state.is_open() && !state.is_preview())
        .aria_label(label);
    let trigger = if caption.is_none() {
        trigger.min_width(f32::from(m.spacing) * 32.5)
    } else {
        trigger
    };
    let clicked = trigger
        .children(|cx| {
            cx.set_accessible_value(Some(shown.clone()));
            text(cx, caption.unwrap_or(&shown))
                .grow(1.)
                .ellipsis(true)
                .semantic_hidden();
            if caption.is_some() {
                return;
            }
            let size = f32::from(m.spacing) * 3.5;
            column(cx)
                .width(size)
                .height(size)
                .shrink(0.)
                .semantic_hidden(true)
                .children(|cx| draw_calendar_icon(cx, f64::from(size)));
        })
        .clicked();
    if clicked {
        if state.is_open() {
            state.close();
        } else {
            state.open();
            cursor = *date;
        }
    }
    let mut chosen = None;
    cx.modal(state)
        .anchored(anchor)
        .title(label)
        .width(f32::from(m.space(58)) + 2.)
        .panel_padding(f32::from(m.spacing))
        .header(false)
        .children(|cx| {
            let mut calendar_state = CalendarState::new(cursor).with_selected(*date);
            let response = super::calendar::calendar_grid(
                cx,
                &mut calendar_state,
                &mut cursor,
                week_start,
                None,
                true,
            );
            if response.changed() || (caption.is_none() && response.day_selected()) {
                chosen = calendar_state.selected();
                cx.close_popover();
            }
        });
    if let Some(chosen) = chosen {
        *date = chosen;
    }
    local.set(DateEntry {
        cursor: if state.is_open() { cursor } else { *date },
        last: *date,
    });
    *date != before
}

// MyGO ui/date.go draws the page outline and header inside a square icon slot.
fn draw_calendar_icon(cx: &mut UiContext, size: f64) {
    use kurbo::{Rect, RoundedRect, Shape};
    if size <= 3. {
        return;
    }
    let page = RoundedRect::new(1., 2., size - 1., size - 1., 2.);
    let header = Rect::new(1., 5., size - 1., 6.2);
    let mut drawing = crate::drawing::Drawing::default();
    drawing.stroke(page.to_path(0.1), Color::Muted, 1.2);
    drawing.fill(header.to_path(0.1), Color::Muted);
    cx.draw(drawing);
}
