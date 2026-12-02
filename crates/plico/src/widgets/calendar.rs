//! Month calendar composed from ordinary controls, styled after MyGO ui/date.go.
//! the widget never reads a clock, so "today" is whatever the caller injects.
mod grid;

use super::column;
use crate::engine::{CharacterShortcuts, CollectionShortcuts};
use crate::{CalendarDate, CalendarState, Color, UiContext, WeekStart};
use crate::{CollectionEvent, Direction, WidgetRole};
use grid::{day_grid, header, weekday_row};

/// Reports a day chosen this frame. In selection mode moving the cursor
/// chooses its new date. In browse and range modes only a confirm action
/// chooses a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CalendarResponse {
    day_selected: bool,
    changed: bool,
}
impl CalendarResponse {
    /// Whether this interaction changed the bound day or selected range.
    pub const fn changed(self) -> bool {
        self.changed
    }

    pub const fn day_selected(self) -> bool {
        self.day_selected
    }
}

/// Show a month grid bound to `state`. Keyboard movement selects a day; in
/// [`crate::CalendarMode::Range`] a second click completes the range and the next
/// click starts over. Days outside the focused month stay clickable but render
/// muted, following MyGO.
#[track_caller]
pub fn calendar(
    cx: &mut UiContext,
    state: &mut CalendarState,
    week_start: WeekStart,
) -> CalendarResponse {
    calendar_with(cx, state, week_start, None)
}

/// Like [`calendar`], with a caller-provided "today" highlighted with a subtle
/// background. Hosts pass the current date from their `Clock`; the widget itself
/// never reads system time.
#[track_caller]
pub fn calendar_with(
    cx: &mut UiContext,
    state: &mut CalendarState,
    week_start: WeekStart,
    today: Option<CalendarDate>,
) -> CalendarResponse {
    calendar_content(cx, state, week_start, today)
}

/// The month picker for popovers and custom surfaces.
/// The parent supplies the surface; MyGO uses seven 32-pixel day columns.
#[track_caller]
pub fn calendar_content(
    cx: &mut UiContext,
    state: &mut CalendarState,
    week_start: WeekStart,
    today: Option<CalendarDate>,
) -> CalendarResponse {
    calendar_view(
        cx,
        state,
        week_start,
        today,
        state.mode() == crate::CalendarMode::Range,
    )
}

/// Navigate without changing the selected day until Enter, Space or a click.
#[track_caller]
pub fn calendar_browse(
    cx: &mut UiContext<'_>,
    state: &mut CalendarState,
    week_start: WeekStart,
    today: Option<CalendarDate>,
) -> CalendarResponse {
    calendar_view(cx, state, week_start, today, true)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Cursor {
    day: CalendarDate,
    displayed: CalendarState,
}

fn start_day(state: &CalendarState) -> CalendarDate {
    state
        .selected()
        .filter(|day| day.first_of_month() == state.month())
        .unwrap_or(state.month())
}

#[track_caller]
fn calendar_view(
    cx: &mut UiContext<'_>,
    state: &mut CalendarState,
    week_start: WeekStart,
    today: Option<CalendarDate>,
    browse: bool,
) -> CalendarResponse {
    let local = cx.state(|| Cursor {
        day: start_day(state),
        displayed: *state,
    });
    let mut cursor = local.get();
    // A controlled single-date picker follows an externally chosen day, even
    // while browsing another month. An explicit month change still wins.
    if state.mode() == crate::CalendarMode::Single
        && cursor.displayed.month() == state.month()
        && cursor.displayed.selected() != state.selected()
        && let Some(day) = state.selected()
    {
        state.set_month(day);
    }
    if cursor.displayed != *state {
        cursor.day = start_day(state);
    }
    let response = calendar_grid(cx, state, &mut cursor.day, week_start, today, browse);
    cursor.displayed = *state;
    local.set(cursor);
    response
}

pub(super) fn calendar_grid(
    cx: &mut UiContext<'_>,
    state: &mut CalendarState,
    cursor: &mut CalendarDate,
    week_start: WeekStart,
    today: Option<CalendarDate>,
    browse: bool,
) -> CalendarResponse {
    let before = *state;
    let mut day_selected = false;
    let mut changed = false;
    let m = cx.theme().metrics;
    let direction = cx.inherited.layout.direction;
    let title = cx.localizer().month_year(state.month());
    column(cx)
        .width(m.space(56) as f32)
        .gap(f32::from(m.spacing) * 0.5)
        .direction(direction)
        .collection(true, false, false, false)
        .semantic_role(WidgetRole::Table)
        .aria_label(&title)
        .children(|cx| {
            cx.engine.collection_shortcuts.insert(
                cx.parent,
                CollectionShortcuts {
                    keys: &[
                        "ArrowLeft",
                        "ArrowRight",
                        "ArrowUp",
                        "ArrowDown",
                        "PageUp",
                        "PageDown",
                        "Home",
                        "End",
                        "Enter",
                        " ",
                        "Space",
                    ],
                    characters: CharacterShortcuts::None,
                },
            );
            for event in cx.engine.take_collection_events(cx.parent) {
                let CollectionEvent::Key(event) = event else {
                    continue;
                };
                if matches!(event.key.as_str(), "Enter" | " " | "Space") {
                    state.select(*cursor);
                    day_selected = true;
                } else if let Some(day) = navigate(*cursor, &event.key, direction)
                    && day != *cursor
                {
                    day_selected |= move_cursor(state, cursor, day, browse);
                    changed = true;
                }
            }
            if let Some(target) = header(cx, *cursor, direction) {
                day_selected |= move_cursor(state, cursor, target, browse);
                cx.request_focus();
                changed = true;
            }
            weekday_row(cx, week_start, direction);
            let pointer = day_grid(cx, state, *cursor, week_start, today, direction);
            cx.set_active_descendant(pointer.active);
            if let Some(day) = pointer.chosen {
                *cursor = day;
                state.set_month(day);
                state.select(day);
                cx.request_focus();
                day_selected = true;
                changed = true;
            }
            if cx.engine.focus_visible_at(cx.parent) {
                column(cx)
                    .absolute(0., 0.)
                    .width_percent(100.)
                    .height_percent(100.)
                    .radius(f32::from(m.radius))
                    .border(2., Color::Focus)
                    .semantic_hidden(true)
                    .end();
            }
        });
    if changed || day_selected {
        cx.request_rebuild();
    }
    CalendarResponse {
        day_selected,
        changed: state.selected() != before.selected()
            || state.selected_range() != before.selected_range(),
    }
}

fn navigate(day: CalendarDate, key: &str, direction: Direction) -> Option<CalendarDate> {
    let next = if direction == Direction::Rtl { -1 } else { 1 };
    match key {
        "ArrowLeft" => day.checked_add_days(-next),
        "ArrowRight" => day.checked_add_days(next),
        "ArrowUp" => day.checked_add_days(-7),
        "ArrowDown" => day.checked_add_days(7),
        "PageUp" => day.checked_add_months(-1),
        "PageDown" => day.checked_add_months(1),
        "Home" => Some(day.first_of_month()),
        "End" => Some(day.last_of_month()),
        _ => None,
    }
}

fn move_cursor(
    state: &mut CalendarState,
    cursor: &mut CalendarDate,
    day: CalendarDate,
    browse: bool,
) -> bool {
    *cursor = day;
    state.set_month(day);
    if !browse {
        state.select(day);
    }
    !browse
}
