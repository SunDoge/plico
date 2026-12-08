//! Compact month pickers: a selected date and a continuous date range.
mod retained;
pub use retained::CalendarPage;

use plico::CalendarDate;

fn date(day: u8) -> CalendarDate {
    CalendarDate::new(2026, 10, day).expect("valid demo date")
}
