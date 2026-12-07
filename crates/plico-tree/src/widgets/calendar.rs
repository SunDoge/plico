//! Calendar views following MyGO ui/date.go at e577a4d7 (MIT, third_party/mygo-LICENSE).

mod grid;

use std::rc::Rc;

use plico::{CalendarDate, CalendarMode, CalendarState, Direction, Localizer, WeekStart};
use plico_renderer::{KeyPhase, SemanticNode, SemanticRole, UiEvent};

use super::{Flex, FlexWidget, column};
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, Length, NodeId, PaintCx,
    Scene, Size, Ui, Widget, WidgetSpec,
};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct CalendarResponse {
    /// A pointer or keyboard interaction selected a date.
    pub day_selected: bool,
    /// The bound date or date range changed.
    pub changed: bool,
}

#[must_use = "call .show(ui) to render"]
pub struct Calendar<'a> {
    state: &'a mut CalendarState,
    localizer: Option<&'a dyn Localizer>,
    week_start: Option<WeekStart>,
    today: Option<CalendarDate>,
    browse: bool,
    focus: bool,
    reset_cursor: bool,
}

pub fn calendar(state: &mut CalendarState) -> Calendar<'_> {
    Calendar {
        state,
        localizer: None,
        week_start: None,
        today: None,
        browse: false,
        focus: false,
        reset_cursor: false,
    }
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
    pub fn locale(mut self, localizer: &'a dyn Localizer) -> Self {
        self.localizer = Some(localizer);
        self
    }

    pub fn week_start(mut self, first_day: WeekStart) -> Self {
        self.week_start = Some(first_day);
        self
    }

    pub fn today(mut self, day: CalendarDate) -> Self {
        self.today = Some(day);
        self
    }

    /// Keep the selected date while navigating. Enter, Space or a click confirms.
    pub fn browse(mut self, browse: bool) -> Self {
        self.browse = browse;
        self
    }

    pub fn request_focus(mut self, request: bool) -> Self {
        self.focus = request;
        self
    }

    pub(super) fn reset_cursor(mut self, reset: bool) -> Self {
        self.reset_cursor = reset;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> CalendarResponse {
        let state = *self.state;
        ui.local(|| Cursor::new(state), |cursor, ui| self.declare(ui, cursor))
    }

    fn declare(self, ui: &mut Ui<'_>, cursor: &mut Cursor) -> CalendarResponse {
        let inherited = ui.env::<Rc<dyn Localizer>>().cloned();
        let locale = self
            .localizer
            .or(inherited.as_deref())
            .unwrap_or_else(|| plico::english());
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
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
                .width(month_width(ui))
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
        let table = ui
            .tree
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<Table>());
        if let Some(table) = table
            && table.active != active
        {
            table.active = active;
            ui.tree.mark_dirty(id, DirtyFlags::ACCESS);
        }
        cursor.displayed = *state;
        if *state != before || picked {
            ui.request_rebuild();
        }
        CalendarResponse {
            day_selected: picked,
            changed: state.selected() != before.selected()
                || state.selected_range() != before.selected_range(),
        }
    }
}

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
        let next = if direction == Direction::Rtl { -1 } else { 1 };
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
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.layout.layout(cx, constraints)
    }

    fn taffy_style(&self) -> taffy::Style {
        self.layout.taffy_style()
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        self.layout.paint(cx, scene);
    }

    fn focusable(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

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
                return EventResult {
                    consume_key_text: true,
                    ..EventResult::REBUILD
                };
            }
            _ => return EventResult::IGNORED,
        };
        self.action = Some(Action::Navigate(movement));
        EventResult {
            consume_key_text: true,
            ..EventResult::REBUILD
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Table;
        node.label = Some(self.label.clone());
        node.active_descendant = self.active.map(NodeId::raw);
        node.states.focusable_collection = true;
    }

    crate::impl_widget_any!();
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
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, widget.action.take())
    }
}
