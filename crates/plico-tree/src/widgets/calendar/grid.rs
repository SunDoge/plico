use plico::{CalendarDate, CalendarState, Direction, Localizer, WeekStart, icons};
use plico_renderer::SemanticRole;

use crate::{
    Align, Color, Component, Justify, NodeId, Ui, component, component_view,
    widgets::{box_, button_base, icon, row, text},
};

#[component]
pub(super) fn header(
    ui: &mut Ui<'_>,
    locale: &dyn Localizer,
    day: CalendarDate,
    direction: Direction,
) -> Option<CalendarDate> {
    let spacing = f32::from(ui.theme().metrics.spacing);
    let previous = locale.text("calendar-previous-month", "Previous month");
    let next = locale.text("calendar-next-month", "Next month");
    let title = locale.month_year(day);
    let (back, forward) = if direction == Direction::Rtl {
        (day.checked_add_months(1), day.checked_add_months(-1))
    } else {
        (day.checked_add_months(-1), day.checked_add_months(1))
    };
    let (left, right) = if direction == Direction::Rtl {
        (next, previous)
    } else {
        (previous, next)
    };
    row()
        .width_full()
        .align(Align::Center)
        .gap(spacing)
        .show(ui, |ui| {
            let a = nav(&left, &icons::CHEVRON_LEFT, back, spacing).show(ui);
            crate::widgets::column()
                .width(0.)
                .min_width(0.)
                .grow(1.)
                .align(Align::Center)
                .show(ui, |ui| {
                    text(title).weight(700).ellipsis(true).show(ui);
                });
            let b = nav(&right, &icons::CHEVRON_RIGHT, forward, spacing).show(ui);
            a.or(b)
        })
        .inner
}

fn nav<'a>(
    label: &'a str,
    glyph: &'static plico::SvgAsset,
    target: Option<CalendarDate>,
    spacing: f32,
) -> impl Component<Response = Option<CalendarDate>> + 'a {
    component_view(move |ui| {
        let radius = f32::from(ui.theme().metrics.radius);
        let response = button_base(label)
            .min_height(f32::from(ui.theme().metrics.control_height))
            .center()
            .keep_focus()
            .disabled(target.is_none())
            .padding_x(spacing * 2.5)
            .padding_y(ui.theme().metrics.control_inset(spacing))
            .radius(radius)
            .background(Color::Control)
            .hover_background(Color::ControlHover)
            .pressed_background(Color::ControlPressed)
            .show_children(ui, |ui| {
                icon(glyph).size(spacing * 1.5, spacing * 2.5).show(ui);
            });
        target.filter(|_| response.clicked())
    })
}

pub(super) fn weekday_row(
    ui: &mut Ui<'_>,
    locale: &dyn Localizer,
    first: WeekStart,
    direction: Direction,
) {
    let font_size = f32::from(ui.theme().metrics.font_size.saturating_sub(2));
    row()
        .width_full()
        .named_semantics(SemanticRole::Row, "")
        .show(ui, |ui| {
            for column in 0..7 {
                let column = visual_column(column, direction);
                let name = locale.weekday((first.sunday_index() + column) % 7);
                row()
                    .key(column)
                    .width(0.)
                    .min_width(0.)
                    .grow(1.)
                    .justify(Justify::Center)
                    .named_semantics(SemanticRole::ColumnHeader, name.as_ref())
                    .show(ui, |ui| {
                        text(name)
                            .font_size(font_size)
                            .color(Color::Muted)
                            .semantic_hidden()
                            .show(ui);
                    });
            }
        });
}

#[derive(Clone, Copy)]
pub(super) struct Month<'a> {
    pub(super) locale: &'a dyn Localizer,
    pub(super) state: &'a CalendarState,
    pub(super) cursor: CalendarDate,
    pub(super) week_start: WeekStart,
    pub(super) today: Option<CalendarDate>,
    pub(super) day_size: Option<f32>,
    pub(super) direction: Direction,
}

pub(super) fn days(ui: &mut Ui<'_>, month: Month<'_>) -> (Option<CalendarDate>, Option<NodeId>) {
    let first = month.state.month();
    let offset = (usize::from(first.weekday()) + 8 - month.week_start.sunday_index()) % 7;
    let metrics = ui.theme().metrics;
    let height = month.day_size.unwrap_or(f32::from(metrics.space(7)));
    let radius = month
        .day_size
        .map_or(f32::from(metrics.radius), |size| size * 0.5);
    let mut chosen = None;
    let mut active = None;
    for week in 0..6 {
        row()
            .key(week)
            .width_full()
            .named_semantics(SemanticRole::Row, "")
            .show(ui, |ui| {
                for column in 0..7 {
                    let index = week * 7 + visual_column(column, month.direction);
                    if let Some(date) = first.checked_add_days(index as i32 - offset as i32) {
                        let (id, clicked) = cell(ui, month, date, height, radius);
                        if date == month.cursor {
                            active = Some(id);
                        }
                        if clicked {
                            chosen = Some(date);
                        }
                    } else {
                        box_()
                            .key(column)
                            .width(0.)
                            .grow(1.)
                            .height(height)
                            .show(ui);
                    }
                }
            });
    }
    (chosen, active)
}

fn cell(
    ui: &mut Ui<'_>,
    month: Month<'_>,
    date: CalendarDate,
    height: f32,
    radius: f32,
) -> (NodeId, bool) {
    let selected = month.state.selected() == Some(date)
        || month.state.selected_range().and_then(|(_, end)| end) == Some(date);
    let in_range = month.state.selected_range().is_some_and(|(start, end)| {
        end.is_some_and(|end| start <= date && end >= date) && !selected
    });
    let background = if selected {
        Some(Color::Accent)
    } else if in_range {
        Some(Color::Selection)
    } else if date == month.cursor {
        Some(Color::ControlHover)
    } else {
        None
    };
    let color = if selected {
        Color::OnAccent
    } else if date.month() != month.state.month().month() {
        Color::Muted
    } else {
        Color::Foreground
    };
    let mut control = button_base(month.locale.full_date(date))
        .key(date)
        .keep_focus()
        .selected(selected)
        .width(0.)
        .min_width(0.)
        .grow(1.)
        .height(height)
        .padding(0.)
        .center()
        .radius(if in_range { 0. } else { radius })
        .hover_background(if selected {
            Color::Accent
        } else {
            Color::ControlHover
        })
        .pressed_background(if selected {
            Color::Accent
        } else {
            Color::ControlPressed
        });
    if let Some(background) = background {
        control = control.background(background);
    }
    if month.today == Some(date) && !selected {
        control = control.border(1., Color::Accent);
    }
    let (id, response) = control.show_children_id(ui, |ui| {
        text(month.locale.time_input_number(date.day(), 1))
            .color(color)
            .semantic_hidden()
            .show(ui);
    });
    (id, response.clicked())
}

fn visual_column(column: usize, direction: Direction) -> usize {
    if direction == Direction::Rtl {
        6 - column
    } else {
        column
    }
}
