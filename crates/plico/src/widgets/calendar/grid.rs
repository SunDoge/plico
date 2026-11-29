use crate::widgets::{button, button_base, column, row, svg, text};
use crate::{
    Align, CalendarDate, CalendarState, Color, Direction, Entity, Justify, UiContext, WeekStart,
    WidgetRole,
};

// MyGO date.go monthChevron, expressed with the shared SVG primitive.
const PREVIOUS: crate::SvgAsset = crate::SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 6 10" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M5.1 1L.9 5l4.2 4"/></svg>"#,
);
const NEXT: crate::SvgAsset = crate::SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 6 10" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M.9 1L5.1 5 .9 9"/></svg>"#,
);

pub(super) fn header(
    cx: &mut UiContext<'_>,
    day: CalendarDate,
    direction: Direction,
) -> Option<CalendarDate> {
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
            svg(cx, icon).size(f32::from(m.spacing) * 1.5, f32::from(m.spacing) * 2.5);
        })
        .clicked()
        .then_some(target)
        .flatten()
}

pub(super) fn weekday_row(cx: &mut UiContext<'_>, week_start: WeekStart, direction: Direction) {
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
pub(super) struct GridResponse {
    pub(super) chosen: Option<CalendarDate>,
    pub(super) active: Option<Entity>,
}

pub(super) fn day_grid(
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
