//! Extract the time control's segments once from the same ICU locale as dates.
use icu_calendar::Gregorian;
use icu_datetime::{FixedCalendarDateTimeFormatter, fieldsets, input::Time, parts};
use plico::{DayPeriods, TimeInputFormat};
use std::{borrow::Cow, fmt, ops::Range};
use writeable::{Part, PartsWrite, Writeable};

#[derive(Default)]
struct TimeParts {
    text: String,
    hour: Range<usize>,
    minute: Range<usize>,
    period: Range<usize>,
}

impl fmt::Write for TimeParts {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.text.push_str(text);
        Ok(())
    }
}

impl PartsWrite for TimeParts {
    type SubPartsWrite = Self;

    fn with_part(
        &mut self,
        part: Part,
        mut write: impl FnMut(&mut Self) -> fmt::Result,
    ) -> fmt::Result {
        let start = self.text.len();
        write(self)?;
        let range = start..self.text.len();
        match part {
            parts::HOUR => self.hour = range,
            parts::MINUTE => self.minute = range,
            parts::DAY_PERIOD => self.period = range,
            _ => {}
        }
        Ok(())
    }
}

pub(super) fn resolve(
    formatter: &FixedCalendarDateTimeFormatter<Gregorian, fieldsets::T>,
) -> TimeInputFormat<'static> {
    let sample = |hour| {
        let mut result = TimeParts::default();
        let time = Time::try_new(hour, 4, 0, 0).expect("valid time format sample");
        formatter
            .format(&time)
            .write_to_parts(&mut result)
            .expect("string sink");
        result
    };
    let am = sample(3);
    let day_periods = (!am.period.is_empty()).then(|| {
        let pm = sample(15);
        DayPeriods {
            am: Cow::Owned(am.text[am.period.clone()].into()),
            pm: Cow::Owned(pm.text[pm.period].into()),
            first: am.period.start < am.hour.start,
        }
    });
    let separator = am.text.get(am.hour.end..am.minute.start).unwrap_or(":");
    TimeInputFormat {
        separator: Cow::Owned(separator.into()),
        day_periods,
    }
}
