use super::{Fixture as View, UI};
use plico::{CalendarDate, CalendarState, Direction, WeekStart};
use plico_tree::{Size, prelude::*};

fn date(day: u32) -> CalendarDate {
    CalendarDate::new(2026, 1, day.try_into().unwrap()).expect("invalid January day")
}

#[derive(Debug)]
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

    fn mount(self, width: u32, height: u32) {
        assert!(width > 0 && height > 0);
        super::mount(View::Calendar(self), Size::new(width as f32, height as f32));
    }
}

#[tyle::export]
pub fn mount_calendar_keyboard(day: u32, rtl: bool) {
    let selected = date(day);
    Fixture::Keyboard {
        state: CalendarState::new(selected).with_selected(selected),
        direction: if rtl { Direction::Rtl } else { Direction::Ltr },
    }
    .mount(400, 330)
}

#[tyle::export]
pub fn mount_calendar_browse() {
    let selected = date(10);
    Fixture::Browse {
        state: CalendarState::new(selected).with_selected(selected),
        choices: 0,
        changes: 0,
    }
    .mount(340, 350)
}

#[tyle::export]
pub fn mount_date_field(day: u32, width: u32) {
    Fixture::Date { day: date(day) }.mount(width, 420)
}

#[tyle::export]
pub fn mount_calendar_card(year: u32, month: u32, range: bool) {
    let anchor = CalendarDate::new(year.try_into().unwrap(), month.try_into().unwrap(), 1)
        .expect("invalid calendar month");
    let state = if range {
        CalendarState::range(anchor)
    } else {
        CalendarState::new(anchor)
    };
    Fixture::Range { state }.mount(920, 700)
}

#[tyle::export]
pub fn mount_calendar_cards() {
    let date = CalendarDate::new(2026, 10, 1).expect("valid fixture anchor");
    Fixture::TwoCards {
        single: CalendarState::new(date),
        range: CalendarState::range(date),
    }
    .mount(920, 700)
}

#[derive(tyle::Tyle)]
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

fn read<T>(get: impl FnOnce(&Fixture) -> T) -> T {
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        View::Calendar(f) => get(f),
        _ => panic!("mount calendar first"),
    })
}

#[tyle::export]
pub fn calendar_card(index: u32) -> CalendarCardState {
    read(|f| match (f, index) {
        (Fixture::Range { state } | Fixture::Keyboard { state, .. }, 0) => state.into(),
        (Fixture::TwoCards { single, .. }, 0) => single.into(),
        (Fixture::TwoCards { range, .. }, 1) => range.into(),
        _ => panic!("no such calendar card"),
    })
}

#[tyle::export]
pub fn date_field_day() -> String {
    read(|f| match f {
        Fixture::Date { day } => day.to_string(),
        _ => panic!("mount date field first"),
    })
}

#[derive(tyle::Tyle)]
pub struct BrowseState {
    choices: u32,
    changes: u32,
}

#[tyle::export]
pub fn calendar_browse_state() -> BrowseState {
    read(|f| match f {
        Fixture::Browse {
            choices, changes, ..
        } => BrowseState {
            choices: *choices,
            changes: *changes,
        },
        _ => panic!("mount browsing calendar first"),
    })
}
