//! A date field with a calendar popover, ported from MyGO's `ui/dateinput.go`
//! and the date half of its date/time pair.
use crate::prelude::*;
use crate::{CalendarDate, CalendarState, PopoverState, WeekStart};

/// The field's remembered calendar state per declaration. It is transient:
/// an open month or a highlighted day never enters checkpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DateEntry {
    calendar: CalendarState,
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
    let before = *date;
    let local = cx.state(|| DateEntry {
        calendar: CalendarState::new(*date).with_selected(*date),
        last: *date,
    });
    let entry = local.get();
    let mut calendar_state = if entry.last == *date {
        entry.calendar
    } else {
        CalendarState::new(*date).with_selected(*date)
    };
    let shown = cx.localizer().short_date(*date);
    let m = cx.theme().metrics;
    let key = cx.engine.auto_key(cx.parent);
    let anchor = cx.anchor_token(key);
    let clicked = button(cx)
        .key(key)
        .min_width(f32::from(m.spacing) * 32.5)
        .popup_trigger(anchor, state.is_open() && !state.is_preview())
        .aria_label(label)
        .children(|cx| {
            cx.set_accessible_value(Some(shown.clone()));
            text(cx, shown.as_str())
                .grow(1.)
                .ellipsis(true)
                .semantic_hidden();
            let size = f32::from(m.spacing) * 3.5;
            column(cx)
                .position(Position::Relative)
                .width(size - 2.)
                .height(size - 3.)
                .radius(2.)
                .shrink(0.)
                .border(1.2, Color::Muted)
                .semantic_hidden(true)
                .children(|cx| {
                    column(cx)
                        .absolute(0., 2.)
                        .width_percent(100.)
                        .height(1.2)
                        .background(Color::Muted)
                        .end();
                });
        })
        .clicked();
    if clicked {
        if state.is_open() {
            state.close();
        } else {
            state.open();
            calendar_state = CalendarState::new(*date).with_selected(*date);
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
            if calendar_browse(cx, &mut calendar_state, week_start, None).day_selected() {
                chosen = calendar_state.selected();
                cx.close_popover();
            }
        });
    if let Some(chosen) = chosen {
        *date = chosen;
    }
    if !state.is_open() {
        calendar_state = CalendarState::new(*date).with_selected(*date);
    }
    local.set(DateEntry {
        calendar: calendar_state,
        last: *date,
    });
    *date != before
}
