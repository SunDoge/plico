use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{CalendarState, WeekStart, prelude::*};
use plico_runtime::HostView;

use crate::session::Session;

fn date(day: u8) -> Result<CalendarDate> {
    CalendarDate::new(2026, 1, day).ok_or_else(|| Error::from_reason("invalid January day"))
}

struct Calendar {
    state: CalendarState,
    direction: Direction,
}
impl HostView for Calendar {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).direction(self.direction).children(|cx| {
            calendar(cx, &mut self.state, WeekStart::Monday);
            button(cx).text("After calendar");
        });
    }
}
struct DateInput {
    day: CalendarDate,
    overlay: PopoverState,
}
impl HostView for DateInput {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        date_input(cx, "Birthday", &mut self.day, &mut self.overlay);
    }
}
struct Booking {
    state: CalendarState,
    choices: usize,
    changes: usize,
}
impl HostView for Booking {
    fn show(&mut self, cx: &mut UiContext) {
        let response = calendar_browse(cx, &mut self.state, WeekStart::Monday, None);
        self.choices += usize::from(response.day_selected());
        self.changes += usize::from(response.changed());
    }
}

#[napi]
pub fn mount_calendar_keyboard(day: u8, rtl: bool) -> Result<Session> {
    let selected = date(day)?;
    Session::mount_component(
        Calendar {
            state: CalendarState::new(selected).with_selected(selected),
            direction: if rtl { Direction::Rtl } else { Direction::Ltr },
        },
        400,
        330,
    )
}

#[napi]
pub fn mount_calendar_browse() -> Result<Session> {
    let selected = date(10)?;
    Session::mount_component(
        Booking {
            state: CalendarState::new(selected).with_selected(selected),
            choices: 0,
            changes: 0,
        },
        340,
        350,
    )
}

#[napi]
pub fn mount_date_field(day: u8, width: u32) -> Result<Session> {
    Session::mount_component(
        DateInput {
            day: date(day)?,
            overlay: PopoverState::default(),
        },
        width,
        420,
    )
}

#[napi(object, object_from_js = false)]
pub struct CalendarBrowseState {
    pub choices: u32,
    pub changes: u32,
}

#[napi(object, object_from_js = false)]
pub struct DateFieldState {
    pub day: String,
    pub open: bool,
}

#[napi]
impl Session {
    #[napi]
    pub fn calendar_selection(&self) -> Result<Option<String>> {
        Ok(self
            .component::<Calendar>()?
            .state
            .selected()
            .map(|value| value.to_string()))
    }

    #[napi]
    pub fn calendar_browse_state(&self) -> Result<CalendarBrowseState> {
        let state = self.component::<Booking>()?;
        Ok(CalendarBrowseState {
            choices: state.choices as u32,
            changes: state.changes as u32,
        })
    }

    #[napi]
    pub fn date_field_state(&self) -> Result<DateFieldState> {
        let state = self.component::<DateInput>()?;
        Ok(DateFieldState {
            day: state.day.to_string(),
            open: state.overlay.is_open(),
        })
    }
}

/// One range-mode card, the scenario under test in the first case.
#[derive(Clone)]
struct RangeCard {
    state: CalendarState,
}
impl HostView for RangeCard {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        calendar(cx, &mut self.state, WeekStart::Monday);
    }
}

/// A single picker plus a range picker, for cross-card navigation isolation.
#[derive(Clone)]
struct TwoCards {
    single: CalendarState,
    range: CalendarState,
}
impl HostView for TwoCards {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        row(cx).gap(24.).children(|cx| {
            calendar_browse(cx, &mut self.single, WeekStart::Sunday, None);
            calendar(cx, &mut self.range, WeekStart::Monday);
        });
    }
}

#[napi]
pub fn mount_calendar_card(year: u16, month: u8, range: bool) -> Result<Session> {
    let anchor = CalendarDate::new(year, month, 1)
        .ok_or_else(|| Error::from_reason("invalid calendar month"))?;
    let state = if range {
        CalendarState::range(anchor)
    } else {
        CalendarState::new(anchor)
    };
    Session::mount_component(RangeCard { state }, 920, 700)
}

#[napi]
pub fn mount_calendar_cards() -> Result<Session> {
    let date = CalendarDate::new(2026, 10, 1).expect("valid fixture anchor");
    Session::mount_component(
        TwoCards {
            single: CalendarState::new(date),
            range: CalendarState::range(date),
        },
        920,
        700,
    )
}

#[napi(object, object_from_js = false)]
pub struct CalendarCardState {
    pub month: String,
    pub selected: Option<String>,
    pub range_start: Option<String>,
    pub range_end: Option<String>,
}

impl From<&CalendarState> for CalendarCardState {
    fn from(state: &CalendarState) -> Self {
        let range = state.selected_range();
        Self {
            month: state.month().to_string(),
            selected: state.selected().map(|date| date.to_string()),
            range_start: range.map(|(start, _)| start.to_string()),
            range_end: range.and_then(|(_, end)| end).map(|date| date.to_string()),
        }
    }
}

#[napi]
impl Session {
    #[napi]
    pub fn calendar_card_state(&self) -> Result<CalendarCardState> {
        Ok((&self.component::<RangeCard>()?.state).into())
    }

    #[napi]
    pub fn calendar_cards_state(&self) -> Result<Vec<CalendarCardState>> {
        let view = self.component::<TwoCards>()?;
        Ok(vec![(&view.single).into(), (&view.range).into()])
    }
}
