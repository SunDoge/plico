//! Calendar views following MyGO ui/date.go at e577a4d7 (MIT, third_party/mygo-LICENSE).

mod grid;

use crate::widget::prelude::*;
use plico::{CalendarDate, CalendarMode, CalendarState, Direction, Localizer, WeekStart};

use super::{Flex, FlexWidget, column};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct CalendarResponse {
    /// A pointer or keyboard interaction selected a date.
    pub day_selected: bool,
    /// The bound date or date range changed.
    pub changed: bool,
}

#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(state)]
pub struct Calendar<'a> {
    state: &'a mut CalendarState,
    localizer: Option<&'a dyn Localizer>,
    week_start: Option<WeekStart>,
    today: Option<CalendarDate>,
    browse: bool,
    focus: bool,
    reset_cursor: bool,
    day_size: Option<f32>,
}

pub fn calendar(state: &mut CalendarState) -> Calendar<'_> {
    Calendar::with_defaults(state)
}

/// Calendar grid width before any surface padding.
pub(super) fn month_width(ui: &Ui<'_>) -> f32 {
    f32::from(ui.theme().metrics.space(56))
}

#[derive(Clone, Copy)]
struct Cursor {
    day: CalendarDate,
    displayed: CalendarState,
}

impl Cursor {
    fn new(state: CalendarState) -> Self {
        let month = state.month();
        let day = state
            .selected()
            .filter(|day| day.first_of_month() == month)
            .unwrap_or(month);
        Self {
            day,
            displayed: state,
        }
    }
}

impl<'a> Calendar<'a> {
    plico::builder_setters! {
        locale(localizer: &'a dyn Localizer) => localizer = Some(localizer);
        week_start(first_day: WeekStart) => week_start = Some(first_day);
        today(day: CalendarDate) => today = Some(day);
        /// Keep the selected date while navigating. Enter, Space or a click confirms.
        browse(browse: bool);
        /// Request circular day cells of this diameter. The grid remains constrained by its parent.
        day_size(size: f32) => day_size = Some(size.max(1.));
        request_focus(request: bool) => focus = request;
    }

    pub(super) fn reset_cursor(mut self, reset: bool) -> Self {
        self.reset_cursor = reset;
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) -> CalendarResponse {
        let state = *self.state;
        ui.local(|| Cursor::new(state), |cursor, ui| self.declare(ui, cursor))
    }

    fn declare(self, ui: &mut Ui<'_>, cursor: &mut Cursor) -> CalendarResponse {
        let inherited = ui.inherited_localizer();
        let locale = self
            .localizer
            .or(inherited.as_deref())
            .unwrap_or_else(|| plico::english());
        let direction = ui.direction();
        let week_start = self.week_start.unwrap_or_else(|| locale.week_start());
        let state = self.state;
        if state.mode() == CalendarMode::Single
            && cursor.displayed.month() == state.month()
            && cursor.displayed.selected() != state.selected()
            && let Some(day) = state.selected()
        {
            state.set_month(day);
        }
        if self.reset_cursor || cursor.displayed != *state {
            *cursor = Cursor::new(*state);
        }

        let before = *state;
        let browse = self.browse || state.mode() == CalendarMode::Range;
        let spacing = f32::from(ui.theme().metrics.spacing);
        let (id, action) = ui.widget(TableSpec {
            layout: column()
                .width(
                    self.day_size
                        .map_or_else(|| month_width(ui), |size| size * 7.),
                )
                .max_width(Length::Percent(100.))
                .gap(spacing * 0.5)
                .shrink(0.),
            label: locale.month_year(state.month()),
        });
        if self.focus {
            ui.set_focus(id);
        }
        let mut picked = false;
        match action {
            Some(Action::Confirm) => {
                state.select(cursor.day);
                picked = true;
            }
            Some(Action::Navigate(key)) => {
                if let Some(day) = key.apply(cursor.day, direction)
                    && day != cursor.day
                {
                    picked = navigate(state, cursor, day, browse);
                }
            }
            None => {}
        }
        let mut active = None;
        ui.with_parent(id, |ui| {
            if let Some(day) = grid::header(ui, locale, cursor.day, direction) {
                picked |= navigate(state, cursor, day, browse);
                ui.set_focus(id);
            }
            grid::weekday_row(ui, locale, week_start, direction);
            let (day, node) = grid::days(
                ui,
                grid::Month {
                    locale,
                    state,
                    cursor: cursor.day,
                    week_start,
                    today: self.today,
                    day_size: self.day_size,
                    direction,
                },
            );
            active = node;
            if let Some(day) = day {
                cursor.day = day;
                state.set_month(day);
                state.select(day);
                ui.set_focus(id);
                picked = true;
            }
        });
        let table = ui.tree.pod_mut(id).widget_mut::<Table>();
        if let Some(table) = table
            && table.active != active
        {
            table.active = active;
            ui.tree.mark_dirty(id, DirtyFlags::ACCESS);
        }
        cursor.displayed = *state;
        ui.request_rebuild_if(*state != before || picked);
        CalendarResponse {
            day_selected: picked,
            changed: state.selected() != before.selected()
                || state.selected_range() != before.selected_range(),
        }
    }
}

leaf_component!(Calendar<'_> => CalendarResponse);

fn navigate(
    state: &mut CalendarState,
    cursor: &mut Cursor,
    day: CalendarDate,
    browse: bool,
) -> bool {
    cursor.day = day;
    state.set_month(day);
    if !browse {
        state.select(day);
    }
    !browse
}

#[derive(Clone, Copy)]
enum Move {
    Left,
    Right,
    Up,
    Down,
    PreviousMonth,
    NextMonth,
    FirstDay,
    LastDay,
}

impl Move {
    fn apply(self, day: CalendarDate, direction: Direction) -> Option<CalendarDate> {
        let next = if direction.is_rtl() { -1 } else { 1 };
        match self {
            Self::Left => day.checked_add_days(-next),
            Self::Right => day.checked_add_days(next),
            Self::Up => day.checked_add_days(-7),
            Self::Down => day.checked_add_days(7),
            Self::PreviousMonth => day.checked_add_months(-1),
            Self::NextMonth => day.checked_add_months(1),
            Self::FirstDay => Some(day.first_of_month()),
            Self::LastDay => Some(day.last_of_month()),
        }
    }
}

enum Action {
    Navigate(Move),
    Confirm,
}

struct Table {
    layout: FlexWidget,
    label: String,
    active: Option<NodeId>,
    action: Option<Action>,
}

impl Widget for Table {
    crate::widget::delegate_widget!(layout: layout, taffy_style, paint);

    crate::widget::capabilities!(focusable = true, interactive = true);

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Key(key) = event else {
            return EventResult::IGNORED;
        };
        if !cx.focused() || key.phase != KeyPhase::Down || !key.modifiers.is_empty() {
            return EventResult::IGNORED;
        }
        let movement = match key.key.as_str() {
            "ArrowLeft" => Move::Left,
            "ArrowRight" => Move::Right,
            "ArrowUp" => Move::Up,
            "ArrowDown" => Move::Down,
            "PageUp" => Move::PreviousMonth,
            "PageDown" => Move::NextMonth,
            "Home" => Move::FirstDay,
            "End" => Move::LastDay,
            "Enter" | " " | "Space" if !key.repeat => {
                self.action = Some(Action::Confirm);
                return EventResult::REBUILD.consuming_key_text();
            }
            _ => return EventResult::IGNORED,
        };
        self.action = Some(Action::Navigate(movement));
        EventResult::REBUILD.consuming_key_text()
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(SemanticRole::Table, &self.label);
        node.active_descendant = self.active.map(NodeId::raw);
        node.states.focusable_collection = true;
    }
}

struct TableSpec {
    layout: Flex,
    label: String,
}

impl WidgetSpec for TableSpec {
    type Widget = Table;
    type Response = Option<Action>;

    fn mount(self) -> (Table, Self::Response) {
        (
            Table {
                layout: self.layout.mount().0,
                label: self.label,
                active: None,
                action: None,
            },
            None,
        )
    }

    fn update(self, widget: &mut Table) -> (DirtyFlags, Self::Response) {
        let (mut dirty, _) = self.layout.update(&mut widget.layout);
        dirty |= update_fields!(widget, self, ACCESS => label);
        (dirty, widget.action.take())
    }
}
