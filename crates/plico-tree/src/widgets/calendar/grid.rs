use plico::{CalendarDate, CalendarState, Direction, Localizer, WeekStart, icons};
use plico_renderer::SemanticRole;

use crate::{
    Align, BuilderExt, Color, Component, Justify, NodeId, Ui, component, component_view,
    widgets::{box_, button_base, control_row, icon, row, text},
};

#[component]
#[rustfmt::skip]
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
    let (back, forward) = if direction.is_rtl() {
        (day.checked_add_months(1), day.checked_add_months(-1))
    } else {
        (day.checked_add_months(-1), day.checked_add_months(1))
    };
    let (left, right) = if direction.is_rtl() { (next, previous) } else { (previous, next) };
    control_row(spacing).width_full().show(ui, |ui| {
        let a = nav(&left, &icons::CHEVRON_LEFT, back, spacing).show(ui);
        crate::widgets::column().flex_width().min_width(0.).align(Align::Center)
            .child(text(title).weight(700).ellipsis(true)).show(ui);
        let b = nav(&right, &icons::CHEVRON_RIGHT, forward, spacing).show(ui);
        a.or(b)
    }).inner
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
            .child(icon(glyph).size(spacing * 1.5, spacing * 2.5))
            .show(ui);
        target.filter(|_| response.clicked())
    })
}

#[rustfmt::skip]
pub(super) fn weekday_row(
    ui: &mut Ui<'_>,
    locale: &dyn Localizer,
    first: WeekStart,
    direction: Direction,
) {
    let font_size = f32::from(ui.theme().metrics.font_size.saturating_sub(2));
    row().width_full().named_semantics(SemanticRole::Row, "").show(ui, |ui| {
        for column in 0..7 {
            let column = visual_column(column, direction);
            let name = locale.weekday((first.sunday_index() + column) % 7);
            row().key(column).flex_width().min_width(0.).justify(Justify::Center)
                .named_semantics(SemanticRole::ColumnHeader, name.as_ref()).child(
                    text(name).font_size(font_size).color(Color::Muted).semantic_hidden()).show(ui);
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

#[rustfmt::skip]
pub(super) fn days(ui: &mut Ui<'_>, month: Month<'_>) -> (Option<CalendarDate>, Option<NodeId>) {
    let dates = month.state.month().month_grid(month.week_start);
    let (weeks, _) = dates.as_chunks::<7>();
    let metrics = ui.theme().metrics;
    let height = month.day_size.unwrap_or(f32::from(metrics.space(7)));
    let radius = month.day_size.map_or(f32::from(metrics.radius), |size| size * 0.5);
    let mut chosen = None;
    let mut active = None;
    for (week, days) in weeks.iter().enumerate() {
        row().key(week).width_full().named_semantics(SemanticRole::Row, "").show(ui, |ui| {
            for column in 0..7 {
                if let Some(date) = days[visual_column(column, month.direction)] {
                    let (id, clicked) = cell(ui, month, date, height, radius);
                    if date == month.cursor {
                        active = Some(id);
                    }
                    if clicked {
                        chosen = Some(date);
                    }
                } else {
                    box_().key(column).flex_width().height(height).show(ui);
                }
            }
        });
    }
    (chosen, active)
}

#[rustfmt::skip]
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
    } else if date == month.cursor { Some(Color::ControlHover) } else { None };
    let color = if selected {
        Color::OnAccent
    } else if date.month() != month.state.month().month() { Color::Muted } else { Color::Foreground };
    let control = button_base(month.locale.full_date(date)).key(date).keep_focus().selected(selected).flex_width()
        .min_width(0.).height(height).padding(0.).center().radius(if in_range { 0. } else { radius })
        .hover_background(if selected { Color::Accent } else { Color::ControlHover })
        .pressed_background(if selected { Color::Accent } else { Color::ControlPressed })
        .when_some(background, |control, background| {
        control.background(background)
    }).when(month.today == Some(date) && !selected, |control| {
        control.border(1., Color::Accent)
    });
    let (id, response) = control.show_children_id(ui, |ui| {
        text(month.locale.time_input_number(date.day(), 1)).color(color).semantic_hidden().show(ui);
    });
    (id, response.clicked())
}

fn visual_column(column: usize, direction: Direction) -> usize {
    if direction.is_rtl() {
        6 - column
    } else {
        column
    }
}
