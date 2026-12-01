// Translated from MyGO ui/chart/time.go. See third_party/README.md.

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, TimeDelta, TimeZone, Timelike};

use super::{Span, Tick, scale::tick_step};

/// A timestamp scale whose ticks follow the time zone of the earlier endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Time<Tz: TimeZone> {
    pub from: DateTime<Tz>,
    pub to: DateTime<Tz>,
}

impl<Tz: TimeZone> Time<Tz> {
    pub const fn new(from: DateTime<Tz>, to: DateTime<Tz>) -> Self {
        Self { from, to }
    }

    pub fn at(&self, value: &DateTime<Tz>) -> f32 {
        let span = self
            .to
            .naive_utc()
            .signed_duration_since(self.from.naive_utc());
        if span.is_zero() {
            return 0.5;
        }
        (value
            .naive_utc()
            .signed_duration_since(self.from.naive_utc())
            .as_seconds_f64()
            / span.as_seconds_f64()) as f32
    }

    pub fn invert(&self, fraction: f32) -> Option<DateTime<Tz>> {
        let span = self
            .to
            .naive_utc()
            .signed_duration_since(self.from.naive_utc())
            .as_seconds_f64();
        let seconds = f64::from(fraction) * span;
        if fraction == 0. {
            return Some(self.from.clone());
        }
        if fraction == 1. {
            return Some(self.to.with_timezone(&self.from.timezone()));
        }
        if !seconds.is_finite() || seconds.abs() >= i64::MAX as f64 {
            return None;
        }
        let whole = seconds.floor();
        let nanos = ((seconds - whole) * 1e9) as u32;
        self.from
            .clone()
            .checked_add_signed(TimeDelta::new(whole as i64, nanos)?)
    }

    pub fn span(&self, lo: &DateTime<Tz>, hi: &DateTime<Tz>) -> Span {
        Span {
            lo: self.at(lo),
            hi: self.at(hi),
        }
    }

    /// Extend both ends to calendar boundaries, keeping the order and local
    /// time zones. If rounding exceeds the representable dates, keep the domain.
    pub fn nice(self, count: usize) -> Self {
        if count == 0 || self.from == self.to {
            return self;
        }
        let reversed = self.from > self.to;
        let (lo, hi) = if reversed {
            (&self.to, &self.from)
        } else {
            (&self.from, &self.to)
        };
        let interval = interval(lo, hi, count);
        let Some(start) = interval.floor(lo.clone()) else {
            return self;
        };
        let Some(end) = interval.ceil(hi.clone()) else {
            return self;
        };
        if reversed {
            Self::new(end, start)
        } else {
            Self::new(start, end)
        }
    }

    pub fn ticks(&self, count: usize) -> Vec<Tick> {
        self.ticks_with(count, default_label)
    }

    pub fn ticks_with(
        &self,
        count: usize,
        mut label: impl FnMut(&DateTime<Tz>) -> String,
    ) -> Vec<Tick> {
        if count == 0 || self.from == self.to {
            return Vec::new();
        }
        let reversed = self.from > self.to;
        let (lo, hi) = if reversed {
            (&self.to, &self.from)
        } else {
            (&self.from, &self.to)
        };
        let interval = interval(lo, hi, count);
        let mut ticks = Vec::new();
        let mut cursor = interval.floor(lo.clone());
        while let Some(tick) = cursor.filter(|tick| tick <= hi) {
            if &tick >= lo {
                ticks.push(Tick {
                    at: self.at(&tick),
                    value: tick.timestamp_millis() as f64,
                    label: label(&tick),
                });
                if ticks.len() == 1000 {
                    break;
                }
            }
            cursor = interval.next(&tick).filter(|next| next > &tick);
        }
        if reversed {
            ticks.reverse();
        }
        ticks
    }
}

#[derive(Clone, Copy)]
enum Interval {
    Millis(u32),
    Seconds(u32),
    Minutes(u32),
    Hours(u32),
    Days(u32),
    Week,
    Months(u32),
    Years(i32),
}

const DAY: u32 = 86_400;
const INTERVALS: &[(u32, Interval)] = &[
    (1, Interval::Seconds(1)),
    (5, Interval::Seconds(5)),
    (15, Interval::Seconds(15)),
    (30, Interval::Seconds(30)),
    (60, Interval::Minutes(1)),
    (300, Interval::Minutes(5)),
    (900, Interval::Minutes(15)),
    (1800, Interval::Minutes(30)),
    (3600, Interval::Hours(1)),
    (10800, Interval::Hours(3)),
    (21600, Interval::Hours(6)),
    (43200, Interval::Hours(12)),
    (DAY, Interval::Days(1)),
    (2 * DAY, Interval::Days(2)),
    (7 * DAY, Interval::Week),
    (30 * DAY, Interval::Months(1)),
    (90 * DAY, Interval::Months(3)),
    (365 * DAY, Interval::Years(1)),
];

fn interval<Tz: TimeZone>(lo: &DateTime<Tz>, hi: &DateTime<Tz>, count: usize) -> Interval {
    let lo_ms = lo.timestamp_millis();
    let hi_ms = hi.timestamp_millis();
    let target = (hi_ms - lo_ms) as f64 / 1000. / count as f64;
    let i = INTERVALS.partition_point(|&(seconds, _)| f64::from(seconds) <= target);
    if i == 0 {
        Interval::Millis(
            (tick_step(lo_ms as f64, hi_ms as f64, count as f64).round() as u32).max(1),
        )
    } else if i == INTERVALS.len() {
        let n = tick_step(
            lo_ms as f64 / (365. * f64::from(DAY) * 1000.),
            hi_ms as f64 / (365. * f64::from(DAY) * 1000.),
            count as f64,
        );
        Interval::Years((n.round() as i32).max(1))
    } else if target / f64::from(INTERVALS[i - 1].0) < f64::from(INTERVALS[i].0) / target {
        INTERVALS[i - 1].1
    } else {
        INTERVALS[i].1
    }
}

impl Interval {
    fn floor<Tz: TimeZone>(self, t: DateTime<Tz>) -> Option<DateTime<Tz>> {
        let nanos = i64::from(t.nanosecond());
        let seconds = i64::from(t.second());
        let minute = i64::from(t.minute());
        match self {
            Self::Millis(n) => {
                t.checked_sub_signed(TimeDelta::nanoseconds(nanos % (i64::from(n) * 1_000_000)))
            }
            Self::Seconds(n) => t.checked_sub_signed(TimeDelta::nanoseconds(
                seconds % i64::from(n) * 1_000_000_000 + nanos,
            )),
            Self::Minutes(n) => t.checked_sub_signed(TimeDelta::nanoseconds(
                (minute % i64::from(n) * 60 + seconds) * 1_000_000_000 + nanos,
            )),
            Self::Hours(n) => hour(t, n, false),
            _ => {
                let zone = t.timezone();
                let date = t.date_naive();
                let start = match self {
                    Self::Days(n) => {
                        date.checked_sub_days(Days::new(u64::from(date.day0() % n)))?
                    }
                    Self::Week => date.checked_sub_days(Days::new(u64::from(
                        date.weekday().num_days_from_sunday(),
                    )))?,
                    Self::Months(n) => {
                        NaiveDate::from_ymd_opt(date.year(), date.month() - date.month0() % n, 1)?
                    }
                    Self::Years(n) => {
                        NaiveDate::from_ymd_opt(date.year() - date.year().rem_euclid(n), 1, 1)?
                    }
                    _ => unreachable!(),
                };
                day_start(&zone, start)
            }
        }
    }

    fn ceil<Tz: TimeZone>(self, t: DateTime<Tz>) -> Option<DateTime<Tz>> {
        let floor = self.floor(t.clone())?;
        if floor == t {
            Some(t)
        } else {
            self.next(&floor)
        }
    }

    fn next<Tz: TimeZone>(self, t: &DateTime<Tz>) -> Option<DateTime<Tz>> {
        match self {
            Self::Millis(n) => t
                .clone()
                .checked_add_signed(TimeDelta::milliseconds(i64::from(n))),
            Self::Seconds(n) => t
                .clone()
                .checked_add_signed(TimeDelta::seconds(i64::from(n))),
            Self::Minutes(n) => t
                .clone()
                .checked_add_signed(TimeDelta::minutes(i64::from(n))),
            Self::Hours(n) => hour(t.clone(), n, true),
            _ => {
                let date = t.date_naive();
                let next = match self {
                    Self::Days(n) => {
                        let next = date.checked_add_days(Days::new(u64::from(n)))?;
                        if next.month() == date.month() {
                            next
                        } else {
                            next.with_day(1)?
                        }
                    }
                    Self::Week => date.checked_add_days(Days::new(7))?,
                    Self::Months(n) => date.checked_add_months(Months::new(n))?,
                    Self::Years(n) => NaiveDate::from_ymd_opt(date.year().checked_add(n)?, 1, 1)?,
                    _ => unreachable!(),
                };
                day_start(&t.timezone(), next)
            }
        }
    }
}

fn hour<Tz: TimeZone>(mut t: DateTime<Tz>, step: u32, forward: bool) -> Option<DateTime<Tz>> {
    const HOUR: i64 = 3_600_000_000_000;
    for _ in 0..48 {
        let remainder = (i64::from(t.minute()) * 60 + i64::from(t.second())) * 1_000_000_000
            + i64::from(t.nanosecond());
        if !forward && remainder == 0 && t.hour().is_multiple_of(step) {
            return Some(t);
        }
        t = if forward {
            t.checked_add_signed(TimeDelta::nanoseconds(HOUR - remainder))?
        } else {
            t.checked_sub_signed(TimeDelta::nanoseconds(if remainder == 0 {
                HOUR
            } else {
                remainder
            }))?
        };
        if forward
            && t.minute() == 0
            && t.second() == 0
            && t.nanosecond() == 0
            && t.hour().is_multiple_of(step)
        {
            return Some(t);
        }
    }
    None
}

fn day_start<Tz: TimeZone>(zone: &Tz, date: NaiveDate) -> Option<DateTime<Tz>> {
    let midnight = date.and_hms_opt(0, 0, 0)?;
    if let Some(time) = zone.from_local_datetime(&midnight).earliest() {
        return Some(time);
    }
    // A zone may skip midnight. Find the first valid local second after it.
    for hour in 1..=48 {
        let end = hour * 3600;
        let candidate = midnight.checked_add_signed(TimeDelta::seconds(end))?;
        if zone.from_local_datetime(&candidate).earliest().is_none() {
            continue;
        }
        let (mut low, mut high) = (end - 3600, end);
        while high - low > 1 {
            let middle = (low + high) / 2;
            let candidate = midnight.checked_add_signed(TimeDelta::seconds(middle))?;
            if zone.from_local_datetime(&candidate).earliest().is_some() {
                high = middle;
            } else {
                low = middle;
            }
        }
        return zone
            .from_local_datetime(&midnight.checked_add_signed(TimeDelta::seconds(high))?)
            .earliest();
    }
    None
}

fn default_label<Tz: TimeZone>(t: &DateTime<Tz>) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month = MONTHS[t.month0() as usize];
    if t.nanosecond() != 0 {
        format!(".{:03}", t.nanosecond() / 1_000_000)
    } else if t.second() != 0 {
        format!(":{:02}", t.second())
    } else if t.minute() != 0 || t.hour() != 0 {
        format!("{:02}:{:02}", t.hour(), t.minute())
    } else if t.day() != 1 {
        format!("{month} {}", t.day())
    } else if t.month() != 1 {
        month.into()
    } else {
        format!("{:04}", t.year())
    }
}
