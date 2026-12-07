use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{CalendarDate, CalendarState, Direction, WeekStart};
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

fn date(day: u8) -> Result<CalendarDate> {
    CalendarDate::new(2026, 1, day).ok_or_else(|| Error::from_reason("invalid January day"))
}

pub(super) enum Fixture {
    Keyboard {
        state: CalendarState,
        direction: Direction,
    },
    Date {
        day: CalendarDate,
    },
    Browse {
        state: CalendarState,
        choices: u32,
        changes: u32,
    },
    Range {
        state: CalendarState,
    },
    TwoCards {
        single: CalendarState,
        range: CalendarState,
    },
}

impl Fixture {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        match self {
            Self::Keyboard { state, direction } => {
                ui.provide(*direction, |ui| {
                    calendar(state).week_start(WeekStart::Monday).show(ui);
                });
                button("After calendar").show(ui);
            }
            Self::Date { day } => {
                date_input("Birthday", day)
                    .width(Length::Percent(100.))
                    .show(ui);
            }
            Self::Browse {
                state,
                choices,
                changes,
            } => {
                let response = calendar(state).browse(true).show(ui);
                *choices += u32::from(response.day_selected);
                *changes += u32::from(response.changed);
            }
            Self::Range { state } => {
                calendar(state).week_start(WeekStart::Monday).show(ui);
            }
            Self::TwoCards { single, range } => {
                row().gap(24.).show(ui, |ui| {
                    calendar(single)
                        .browse(true)
                        .week_start(WeekStart::Sunday)
                        .show(ui);
                    calendar(range).week_start(WeekStart::Monday).show(ui);
                });
            }
        }
    }

    fn mount(self, width: u32, height: u32) -> Result<TreeSession> {
        if width == 0 || height == 0 {
            return Err(Error::from_reason("viewport size must be positive"));
        }
        let tester = TreeTester::with_viewport(
            Controls::Calendar(self),
            Size::new(width as f32, height as f32),
        );
        Ok(TreeSession::mount(tester))
    }
}

#[napi]
pub fn mount_calendar_keyboard(day: u8, rtl: bool) -> Result<TreeSession> {
    let selected = date(day)?;
    Fixture::Keyboard {
        state: CalendarState::new(selected).with_selected(selected),
        direction: if rtl { Direction::Rtl } else { Direction::Ltr },
    }
    .mount(400, 330)
}

#[napi]
pub fn mount_calendar_browse() -> Result<TreeSession> {
    let selected = date(10)?;
    Fixture::Browse {
        state: CalendarState::new(selected).with_selected(selected),
        choices: 0,
        changes: 0,
    }
    .mount(340, 350)
}

#[napi]
pub fn mount_date_field(day: u8, width: u32) -> Result<TreeSession> {
    Fixture::Date { day: date(day)? }.mount(width, 420)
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
impl TreeSession {
    #[napi]
    pub fn calendar_selection(&self) -> Result<Option<String>> {
        match self.tester.view() {
            Controls::Calendar(Fixture::Keyboard { state, .. }) => {
                Ok(state.selected().map(|date| date.to_string()))
            }
            _ => Err(Error::from_reason(
                "session does not contain a keyboard calendar",
            )),
        }
    }

    #[napi]
    pub fn calendar_browse_state(&self) -> Result<CalendarBrowseState> {
        match self.tester.view() {
            Controls::Calendar(Fixture::Browse {
                choices, changes, ..
            }) => Ok(CalendarBrowseState {
                choices: *choices,
                changes: *changes,
            }),
            _ => Err(Error::from_reason(
                "session does not contain a browse calendar",
            )),
        }
    }

    #[napi]
    pub fn date_field_state(&self) -> Result<DateFieldState> {
        match self.tester.view() {
            Controls::Calendar(Fixture::Date { day }) => Ok(DateFieldState {
                day: day.to_string(),
                open: self
                    .tester
                    .find("Birthday")
                    .and_then(|node| node.states.expanded)
                    .unwrap_or(false),
            }),
            _ => Err(Error::from_reason("session does not contain a date field")),
        }
    }
}

#[napi]
pub fn mount_calendar_card(year: u16, month: u8, range: bool) -> Result<TreeSession> {
    let anchor = CalendarDate::new(year, month, 1)
        .ok_or_else(|| Error::from_reason("invalid calendar month"))?;
    let state = if range {
        CalendarState::range(anchor)
    } else {
        CalendarState::new(anchor)
    };
    Fixture::Range { state }.mount(920, 700)
}

#[napi]
pub fn mount_calendar_cards() -> Result<TreeSession> {
    let date = CalendarDate::new(2026, 10, 1).expect("valid fixture anchor");
    Fixture::TwoCards {
        single: CalendarState::new(date),
        range: CalendarState::range(date),
    }
    .mount(920, 700)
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
impl TreeSession {
    #[napi]
    pub fn calendar_card_state(&self) -> Result<CalendarCardState> {
        match self.tester.view() {
            Controls::Calendar(Fixture::Range { state }) => Ok(state.into()),
            _ => Err(Error::from_reason(
                "session does not contain a calendar card",
            )),
        }
    }

    #[napi]
    pub fn calendar_cards_state(&self) -> Result<Vec<CalendarCardState>> {
        match self.tester.view() {
            Controls::Calendar(Fixture::TwoCards { single, range }) => {
                Ok(vec![single.into(), range.into()])
            }
            _ => Err(Error::from_reason(
                "session does not contain two calendar cards",
            )),
        }
    }
}
