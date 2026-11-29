//! Segmented time entry following MyGO's `ui/timeinput.go`.
use crate::engine::{CharacterShortcuts, CollectionShortcuts};
use crate::prelude::*;
use crate::{CollectionEvent, DayPeriods, Entity, TimeOfDay};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Segment {
    Hour,
    Minute,
    Period,
}

impl Segment {
    fn range(self, twelve: bool) -> std::ops::RangeInclusive<u8> {
        match self {
            Self::Hour if twelve => 1..=12,
            Self::Hour => 0..=23,
            Self::Minute => 0..=59,
            Self::Period => 0..=1,
        }
    }

    fn read(self, time: TimeOfDay, twelve: bool) -> u8 {
        match self {
            Self::Hour if twelve => (time.hour() + 11) % 12 + 1,
            Self::Hour => time.hour(),
            Self::Minute => time.minute(),
            Self::Period => time.hour() / 12,
        }
    }

    fn write(self, time: &mut TimeOfDay, twelve: bool, value: u8) {
        let (hour, minute) = match self {
            Self::Hour if twelve => (time.hour() / 12 * 12 + value % 12, time.minute()),
            Self::Hour => (value, time.minute()),
            Self::Minute => (time.hour(), value),
            Self::Period => (time.hour() % 12 + value * 12, time.minute()),
        };
        *time = TimeOfDay::new(hour, minute).expect("time segment range was checked");
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Entry {
    segments: [Option<Entity>; 3],
    pending: Option<(Segment, u8, Duration)>,
    last: Option<TimeOfDay>,
}

fn period_keys(periods: &DayPeriods<'_>) -> [char; 4] {
    [
        periods.am.chars().next().unwrap_or('a'),
        periods.pm.chars().next().unwrap_or('p'),
        'a',
        'p',
    ]
}

fn edit_segment(
    time: &mut TimeOfDay,
    periods: Option<&DayPeriods<'_>>,
    order: &[Segment],
    index: usize,
    key: &str,
    pending: &mut Option<(Segment, u8, Duration)>,
    now: Duration,
) -> Option<Segment> {
    let segment = order[index];
    let twelve = periods.is_some();
    match key {
        "ArrowLeft" | "ArrowRight" => {
            let next = if key == "ArrowLeft" {
                index.checked_sub(1)
            } else {
                Some(index + 1)
            };
            *pending = None;
            return next.and_then(|index| order.get(index)).copied();
        }
        "ArrowUp" | "ArrowDown" => {
            let step = if key == "ArrowUp" { 1 } else { -1 };
            let range = segment.range(twelve);
            let lo = i16::from(*range.start());
            let span = i16::from(*range.end()) - lo + 1;
            let value = i16::from(segment.read(*time, twelve));
            let next = lo + (value - lo + step).rem_euclid(span);
            segment.write(time, twelve, next as u8);
            *pending = None;
        }
        character if segment == Segment::Period => {
            if let Some((key, periods)) = character.chars().next().zip(periods) {
                let [am, pm, _, _] = period_keys(periods);
                if key.to_lowercase().eq(pm.to_lowercase()) || key.eq_ignore_ascii_case(&'p') {
                    segment.write(time, twelve, 1);
                } else if key.to_lowercase().eq(am.to_lowercase()) || key.eq_ignore_ascii_case(&'a')
                {
                    segment.write(time, twelve, 0);
                }
            }
        }
        digit => {
            if let Some(digit) = digit.chars().next().and_then(|ch| ch.to_digit(10)) {
                let digit = digit as u8;
                let max = *segment.range(twelve).end();
                let previous = pending
                    .filter(|(owner, _, _)| *owner == segment)
                    .map(|(_, digit, _)| digit);
                let pair = previous
                    .map(|first| first * 10 + digit)
                    .filter(|&v| v <= max);
                let value = pair.unwrap_or(digit);
                if value >= *segment.range(twelve).start() {
                    segment.write(time, twelve, value);
                }
                let finished = pair.is_some() || u16::from(value) * 10 > u16::from(max);
                *pending = (!finished).then_some((segment, digit, now));
                if finished && segment == Segment::Hour {
                    return Some(Segment::Minute);
                }
            }
        }
    }
    None
}

/// Edit a time of day in separately focusable hour, minute and optional day
/// period segments. The localizer supplies regional formatting. Up and Down
/// step the focused segment, Left and Right move focus, and typing digits
/// applies them immediately. Returns whether an input action edited the value.
#[track_caller]
pub fn time_input(cx: &mut UiContext, label: &str, time: &mut TimeOfDay) -> bool {
    let before = *time;
    let locale = cx.localizer();
    let format = locale.time_input_format();
    let periods = format.day_periods.as_ref();
    let twelve = periods.is_some();
    let order: &[Segment] = match periods {
        Some(periods) if periods.first => &[Segment::Period, Segment::Hour, Segment::Minute],
        Some(_) => &[Segment::Hour, Segment::Minute, Segment::Period],
        None => &[Segment::Hour, Segment::Minute],
    };
    let state = cx.state(Entry::default);
    let mut entry = state.get();
    let focused = cx.engine.focused();
    let now = cx.now();
    if entry.last != Some(*time)
        || entry.pending.is_some_and(|(segment, _, since)| {
            entry.segments[segment as usize] != focused
                || now.saturating_sub(since) >= Duration::from_secs(1)
        })
    {
        entry.pending = None;
    }
    let mut focus_request = None;
    if !cx.inherited.disabled {
        for (index, &segment) in order.iter().enumerate() {
            let Some(entity) = entry.segments[segment as usize] else {
                continue;
            };
            let absolute = cx
                .engine
                .value(entity)
                .map(CollectionEvent::SetNumericValue);
            for event in absolute
                .into_iter()
                .chain(cx.engine.take_collection_events(entity))
            {
                match event {
                    CollectionEvent::SetNumericValue(input) => {
                        let range = segment.range(twelve);
                        let value = input
                            .round()
                            .clamp(f64::from(*range.start()), f64::from(*range.end()));
                        segment.write(time, twelve, value as u8);
                        entry.pending = None;
                    }
                    CollectionEvent::Key(key) => {
                        if let Some(next) = edit_segment(
                            time,
                            periods,
                            order,
                            index,
                            &key.key,
                            &mut entry.pending,
                            now,
                        ) {
                            focus_request = Some(next);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let active = focus_request.is_some()
        || focused.is_some_and(|focus| entry.segments.contains(&Some(focus)));
    let metrics = cx.theme().metrics;
    let spacing = f32::from(metrics.spacing);
    let mut segments = [None; 3];
    row(cx)
        .direction(crate::Direction::Ltr)
        .align(Align::Center)
        .padding_x(spacing * 2.)
        .padding_y(spacing * 1.5)
        .radius(metrics.radius.into())
        .background(Color::Surface)
        .border(1., if active { Color::Accent } else { Color::Border })
        .shrink(0.)
        .semantic_role(crate::WidgetRole::Group)
        .aria_label(label)
        .children(|cx| {
            for (index, &segment) in order.iter().enumerate() {
                if segment == Segment::Minute {
                    text(cx, format.separator.as_ref())
                        .color(Color::Muted)
                        .padding_x(1)
                        .semantic_hidden();
                } else if index > 0 {
                    row(cx).width(spacing).semantic_hidden(true).end();
                }
                let name = match segment {
                    Segment::Hour => locale.text("time-hours", "hours"),
                    Segment::Minute => locale.text("time-minutes", "minutes"),
                    Segment::Period => locale.text("time-day-period", "AM/PM"),
                };
                let name = if label.is_empty() {
                    name.into_owned()
                } else {
                    format!("{label} {name}")
                };
                let range = segment.range(twelve);
                let mut value = f64::from(segment.read(*time, twelve));
                let selected = if let Some(request) = focus_request {
                    request == segment
                } else {
                    focused.is_some() && entry.segments[segment as usize] == focused
                };
                let response = cx.keyed(segment as u64, |cx| {
                    cx.value_control_with(
                        &name,
                        &mut value,
                        f64::from(*range.start())..=f64::from(*range.end()),
                        1.,
                        crate::WidgetRole::SpinButton,
                        crate::FlexDirection::Row,
                        |mut style| {
                            style.layout.direction = crate::Direction::Ltr;
                            style.radius = spacing;
                            style.min_height = Some(0.);
                            style.padding_x = Some(spacing * 0.5);
                            if selected {
                                style.background = Some(Color::Accent);
                            }
                            style
                        },
                        |cx, value| {
                            let period = periods.filter(|_| segment == Segment::Period);
                            let display = if let Some(periods) = period {
                                if *value == 0. {
                                    periods.am.to_string()
                                } else {
                                    periods.pm.to_string()
                                }
                            } else {
                                let width = if twelve && segment == Segment::Hour {
                                    1
                                } else {
                                    2
                                };
                                locale.time_input_number(*value as u8, width)
                            };
                            cx.engine.collection_shortcuts.insert(
                                cx.parent,
                                CollectionShortcuts {
                                    keys: &["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"],
                                    characters: period
                                        .map_or(CharacterShortcuts::AsciiDigits, |periods| {
                                            CharacterShortcuts::OneOf(period_keys(periods))
                                        }),
                                },
                            );
                            if period.is_some() {
                                cx.set_accessible_value(Some(display.clone()));
                            }
                            let mut value = text(cx, &display).semantic_hidden();
                            if selected {
                                value = value.color(Color::OnAccent);
                            }
                            value.finish_entity();
                            if focus_request == Some(segment) {
                                cx.request_focus();
                            }
                            cx.parent
                        },
                    )
                });
                segment.write(time, twelve, value as u8);
                segments[segment as usize] = Some(response.inner);
            }
        });
    entry.segments = segments;
    entry.last = Some(*time);
    state.set(entry);
    *time != before
}
