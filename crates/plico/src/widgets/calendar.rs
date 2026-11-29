//! Month calendar composed from ordinary controls, styled after MyGO ui/date.go.
//! the widget never reads a clock, so "today" is whatever the caller injects.
use super::{button, button_base, column, row, text};
use crate::engine::{CharacterShortcuts, CollectionShortcuts};
use crate::{CollectionEvent, Direction, Entity, WidgetRole};
// MyGO date.go monthChevron, expressed with the shared SVG primitive.
const PREVIOUS: crate::SvgAsset = crate::SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 6 10" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M5.1 1L.9 5l4.2 4"/></svg>"#,
);
const NEXT: crate::SvgAsset = crate::SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 6 10" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M.9 1L5.1 5 .9 9"/></svg>"#,
);
use crate::{Align, CalendarDate, CalendarState, Color, Justify, UiContext, WeekStart};

/// Reports a day chosen this frame. In selection mode moving the cursor
/// chooses its new date. In browse and range modes only a confirm action
/// chooses a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CalendarResponse {
    day_selected: bool,
}
impl CalendarResponse {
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
    if cursor.displayed != *state {
        cursor.day = start_day(state);
    }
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
                    state.select(cursor.day);
                    day_selected = true;
                } else if let Some(day) = navigate(cursor.day, &event.key, direction)
                    && day != cursor.day
                {
                    day_selected |= move_cursor(state, &mut cursor.day, day, browse);
                    changed = true;
                }
            }
            if let Some(target) = header(cx, cursor.day, direction) {
                day_selected |= move_cursor(state, &mut cursor.day, target, browse);
                cx.request_focus();
                changed = true;
            }
            weekday_row(cx, week_start, direction);
            let pointer = day_grid(cx, state, cursor.day, week_start, today, direction);
            cx.set_active_descendant(pointer.active);
            if let Some(day) = pointer.chosen {
                cursor.day = day;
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
    cursor.displayed = *state;
    local.set(cursor);
    CalendarResponse { day_selected }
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

fn header(cx: &mut UiContext<'_>, day: CalendarDate, direction: Direction) -> Option<CalendarDate> {
    let heading = cx.localizer().month_year(day);
    let previous = cx.tr("calendar-previous-month", "Previous month");
    let next = cx.tr("calendar-next-month", "Next month");
    let m = cx.theme().metrics;
    let (back, forward) = if direction == Direction::Rtl {
        (&NEXT, &PREVIOUS)
    } else {
        (&PREVIOUS, &NEXT)
    };
    row(cx)
        .width_percent(100.)
        .direction(direction)
        .gap(m.spacing)
        .align(Align::Center)
        .children(|cx| {
            let backward = nav_button(cx, &previous, back, day.checked_add_months(-1));
            column(cx)
                .grow(1.)
                .align(Align::Center)
                .justify(Justify::Center)
                .children(|cx| {
                    text(cx, heading.as_str())
                        .font_size(m.font_size)
                        .weight(700);
                });
            let forward = nav_button(cx, &next, forward, day.checked_add_months(1));
            backward.or(forward)
        })
        .inner
}

fn nav_button(
    cx: &mut UiContext<'_>,
    label: &str,
    icon: &'static crate::SvgAsset,
    target: Option<CalendarDate>,
) -> Option<CalendarDate> {
    let m = cx.theme().metrics;
    button_base(cx, label)
        .min_height(0.)
        .padding_x(f32::from(m.spacing) * 2.5)
        .padding_y(m.space(1))
        .radius(f32::from(m.radius))
        .background(Color::Control)
        .hover_background(Color::ControlHover)
        .pressed_background(Color::ControlPressed)
        .tab_stop(false)
        .keep_pointer_focus()
        .disabled(target.is_none())
        .children(|cx| {
            super::svg(cx, icon).size(f32::from(m.spacing) * 1.5, f32::from(m.spacing) * 2.5);
        })
        .clicked()
        .then_some(target)
        .flatten()
}

fn weekday_row(cx: &mut UiContext<'_>, week_start: WeekStart, direction: Direction) {
    let m = cx.theme().metrics;
    let locale = cx.localizer();
    row(cx)
        .direction(direction)
        .semantic_role(WidgetRole::TableRow)
        .children(|cx| {
            for i in 0..7 {
                text(cx, locale.weekday((week_start.sunday_index() + i) % 7))
                    .width(m.space(8))
                    .font_size(m.font_size.saturating_sub(2))
                    .color(Color::Muted)
                    .text_align(Align::Center)
                    .semantic_role(WidgetRole::ColumnHeader);
            }
        });
}

#[derive(Default)]
struct GridResponse {
    chosen: Option<CalendarDate>,
    active: Option<Entity>,
}

fn day_grid(
    cx: &mut UiContext<'_>,
    state: &CalendarState,
    cursor: CalendarDate,
    week_start: WeekStart,
    today: Option<CalendarDate>,
    direction: Direction,
) -> GridResponse {
    let first = state.month();
    // CalendarDate numbers weekdays from Monday; localized labels start on Sunday.
    let first_column = (usize::from(first.weekday()) + 8 - week_start.sunday_index()) % 7;
    let m = cx.theme().metrics;
    let mut response = GridResponse::default();
    for week in 0..6 {
        row(cx)
            .direction(direction)
            .semantic_role(WidgetRole::TableRow)
            .children(|cx| {
                for column_index in 0..7 {
                    let offset = week * 7 + column_index - first_column as i32;
                    if let Some(date) = first.checked_add_days(offset) {
                        let (entity, clicked) =
                            cx.capture_element(|cx| day_cell(cx, state, date, cursor, today));
                        if clicked {
                            response.chosen = Some(date);
                        }
                        if date == cursor {
                            response.active = entity;
                        }
                    } else {
                        column(cx)
                            .width(m.space(8))
                            .height(m.space(7))
                            .semantic_hidden(true)
                            .end();
                    }
                }
            });
    }
    response
}

fn day_cell(
    cx: &mut UiContext<'_>,
    state: &CalendarState,
    date: CalendarDate,
    cursor: CalendarDate,
    today: Option<CalendarDate>,
) -> bool {
    let m = cx.theme().metrics;
    let locale = cx.localizer();
    let outside = date.month() != state.month().month();
    let selected = state.selected_day(date);
    let in_range = !selected && state.in_range(date);
    let mut cell = button(cx)
        .text(locale.time_input_number(date.day(), 1))
        .aria_label(locale.full_date(date))
        .width(m.space(8))
        .height(m.space(7) as f32)
        .min_height(0.)
        .padding(0)
        .font_size(m.font_size)
        .weight(400)
        .border(0., Color::Border)
        .ghost()
        .hover_background(Color::ControlHover)
        .pressed_background(Color::ControlPressed)
        .radius(m.radius as f32)
        .composite_item()
        .semantic_selected(selected);
    if outside {
        cell = cell.color(Color::Muted);
    }
    if selected {
        cell = cell
            .background(Color::Accent)
            .color(Color::OnAccent)
            .hover_background(Color::Accent)
            .pressed_background(Color::Accent);
    } else if in_range {
        cell = cell.background(Color::Selection).radius(0.);
    } else if date == cursor {
        cell = cell.background(Color::ControlHover);
    }
    if today == Some(date) && !selected {
        cell = cell.border(1., Color::Accent);
    }
    cell.clicked()
}
