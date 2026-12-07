//! Localized segmented time entry following MyGO ui/timeinput.go.

mod segment;

use crate::{
    Align, Color, NodeId, Ui,
    widgets::{box_, button_base, row, text},
};
use plico::{DayPeriods, Localizer, TimeOfDay};
use segment::{Action, SegmentSpec};
use std::{borrow::Cow, rc::Rc, time::Duration};

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
enum Part {
    Hour,
    Minute,
    Period,
}

impl Part {
    fn range(self, twelve: bool) -> (u8, u8) {
        match self {
            Self::Hour if twelve => (1, 12),
            Self::Hour => (0, 23),
            Self::Minute => (0, 59),
            Self::Period => (0, 1),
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
        if let Some(time_of_day) = TimeOfDay::new(hour, minute) {
            *time = time_of_day;
        }
    }

    fn label(self, locale: &dyn Localizer) -> Cow<'_, str> {
        match self {
            Self::Hour => locale.text("time-hours", "hours"),
            Self::Minute => locale.text("time-minutes", "minutes"),
            Self::Period => locale.text("time-day-period", "AM/PM"),
        }
    }
}

#[derive(Default)]
struct State {
    ids: [Option<NodeId>; 3],
    pending: Option<(Part, u8, Duration)>,
    last: Option<TimeOfDay>,
}

#[must_use = "call .show(ui) to render"]
pub struct TimeInput<'a> {
    label: Cow<'a, str>,
    time: &'a mut TimeOfDay,
    locale: Option<&'a dyn Localizer>,
}

pub fn time_input<'a>(label: impl Into<Cow<'a, str>>, time: &'a mut TimeOfDay) -> TimeInput<'a> {
    TimeInput {
        label: label.into(),
        time,
        locale: None,
    }
}

impl<'a> TimeInput<'a> {
    pub fn locale(mut self, locale: &'a dyn Localizer) -> Self {
        self.locale = Some(locale);
        self
    }

    /// Returns true when an edit changes the bound time.
    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        ui.local(State::default, |state, ui| self.declare(ui, state))
    }

    fn declare(self, ui: &mut Ui<'_>, state: &mut State) -> bool {
        let before = *self.time;
        let inherited = ui.env::<Rc<dyn Localizer>>().cloned();
        let locale = self
            .locale
            .or(inherited.as_deref())
            .unwrap_or_else(|| plico::english());
        let format = locale.time_input_format();
        let periods = format.day_periods.as_ref();
        let twelve = periods.is_some();
        let order: &[Part] = match periods {
            Some(periods) if periods.first => &[Part::Period, Part::Hour, Part::Minute],
            Some(_) => &[Part::Hour, Part::Minute, Part::Period],
            None => &[Part::Hour, Part::Minute],
        };
        let now = ui.now();
        if state.last != Some(before)
            || state.pending.is_some_and(|(part, _, since)| {
                now.saturating_sub(since) >= Duration::from_secs(1)
                    || !state.ids[part as usize].is_some_and(|id| ui.is_focused(id))
            })
        {
            state.pending = None;
        }
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let focused = state.ids.iter().flatten().any(|&id| ui.is_focused(id));
        let mut target = None;
        let mut ids = [None; 3];
        row()
            .group(self.label.as_ref())
            .align(Align::Center)
            .padding_x(spacing * 2.)
            .padding_y(spacing * 1.5)
            .radius(f32::from(metrics.radius))
            .background(Color::Surface)
            .border(
                1.,
                if focused {
                    Color::Accent
                } else {
                    Color::Border
                },
            )
            .shrink(0.)
            .show(ui, |ui| {
                for (index, &part) in order.iter().enumerate() {
                    if part == Part::Minute {
                        row().padding_x(1.).show(ui, |ui| {
                            text(format.separator.as_ref())
                                .color(Color::Muted)
                                .semantic_hidden()
                                .show(ui);
                        });
                    } else if index > 0 {
                        box_().width(spacing).show(ui);
                    }
                    let value = part.read(*self.time, twelve);
                    let range = part.range(twelve);
                    let selected = state.ids[part as usize].is_some_and(|id| ui.is_focused(id));
                    let label = if self.label.is_empty() {
                        part.label(locale).into_owned()
                    } else {
                        format!("{} {}", self.label, part.label(locale))
                    };
                    let mut visual = button_base(label)
                        .radius(spacing)
                        .padding(0.)
                        .padding_x(spacing * 0.5);
                    if selected {
                        visual = visual.background(Color::Accent);
                    }
                    let day_period = periods.filter(|_| part == Part::Period);
                    let display = if let Some(periods) = day_period {
                        if value == 0 {
                            periods.am.to_string()
                        } else {
                            periods.pm.to_string()
                        }
                    } else {
                        let width = if part == Part::Hour && twelve { 1 } else { 2 };
                        locale.time_input_number(value, width)
                    };
                    let (id, action, _) = ui.keyed(part, |ui| {
                        ui.container(
                            SegmentSpec {
                                visual,
                                range,
                                value,
                                day_period: day_period.map(|_| display.as_str()),
                                initials: day_period.map(period_initials),
                            },
                            |ui| {
                                text(display.as_str())
                                    .semantic_hidden()
                                    .color(if selected {
                                        Color::OnAccent
                                    } else {
                                        Color::Foreground
                                    })
                                    .show(ui);
                            },
                        )
                    });
                    ids[part as usize] = Some(id);
                    if let Some(action) = action {
                        target = edit(self.time, part, action, twelve, &mut state.pending, now);
                        if let Action::Move(delta) = action {
                            target = index
                                .checked_add_signed(delta)
                                .and_then(|index| order.get(index))
                                .copied();
                        }
                    }
                }
            });
        state.ids = ids;
        if let Some(id) = target.and_then(|part| ids[part as usize]) {
            ui.set_focus(id);
        }
        state.last = Some(*self.time);
        if before != *self.time || target.is_some() {
            ui.request_rebuild();
        }
        before != *self.time
    }
}

fn period_initials(periods: &DayPeriods<'_>) -> [char; 2] {
    [
        periods.am.chars().next().unwrap_or('a'),
        periods.pm.chars().next().unwrap_or('p'),
    ]
}

fn edit(
    time: &mut TimeOfDay,
    part: Part,
    action: Action,
    twelve: bool,
    pending: &mut Option<(Part, u8, Duration)>,
    now: Duration,
) -> Option<Part> {
    let (lo, hi) = part.range(twelve);
    let previous = pending.take();
    match action {
        Action::Move(_) => {}
        Action::Step(step) => {
            let current = i16::from(part.read(*time, twelve));
            let low = i16::from(lo);
            let span = i16::from(hi - lo) + 1;
            part.write(
                time,
                twelve,
                (low + (current - low + i16::from(step)).rem_euclid(span)) as u8,
            );
        }
        Action::Value(value) => part.write(time, twelve, value.clamp(lo, hi)),
        Action::Digit(digit) => {
            let pair = previous
                .filter(|(owner, _, _)| *owner == part)
                .map(|(_, first, _)| first * 10 + digit)
                .filter(|&value| value <= hi);
            let value = pair.unwrap_or(digit);
            if value >= lo {
                part.write(time, twelve, value);
            }
            let finished = pair.is_some() || u16::from(value) * 10 > u16::from(hi);
            *pending = (!finished).then_some((part, digit, now));
            if finished && part == Part::Hour {
                return Some(Part::Minute);
            }
        }
    }
    None
}
