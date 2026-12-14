//! Inclusive date ranges, following MyGO ui/daterange.go @ 492277acc.
//! See licenses/mygo-MIT.txt.
use super::{
    calendar::{calendar, month_width},
    date_input::date_trigger,
    popup::{Placement, Portal},
    row,
};
use crate::{Length, Ui};
use plico::{CalendarDate, CalendarState, Direction};
use plico_renderer::SemanticRole;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRange {
    first: CalendarDate,
    last: CalendarDate,
}

impl DateRange {
    pub fn new(a: CalendarDate, b: CalendarDate) -> Self {
        Self {
            first: a.min(b),
            last: a.max(b),
        }
    }
    pub fn start(self) -> CalendarDate {
        self.first
    }
    pub fn end(self) -> CalendarDate {
        self.last
    }
    pub fn contains(self, day: CalendarDate) -> bool {
        (self.first..=self.last).contains(&day)
    }
}

struct Draft {
    bound: Option<DateRange>,
    calendar: CalendarState,
}

impl Draft {
    fn new(value: Option<DateRange>, initial: CalendarDate) -> Self {
        let mut calendar = CalendarState::range(value.map_or(initial, DateRange::start));
        if let Some(r) = value {
            calendar.select(r.first);
            calendar.select(r.last);
        }
        Self {
            bound: value,
            calendar,
        }
    }
}

#[must_use]
pub struct RangeCalendar<'a> {
    value: &'a mut Option<DateRange>,
    initial: CalendarDate,
    months: usize,
    focus: bool,
}

pub fn range_calendar(value: &mut Option<DateRange>, initial: CalendarDate) -> RangeCalendar<'_> {
    RangeCalendar {
        value,
        initial,
        months: 1,
        focus: false,
    }
}

impl RangeCalendar<'_> {
    pub fn months(mut self, months: usize) -> Self {
        self.months = months.clamp(1, 3);
        self
    }
    pub fn request_focus(mut self, enabled: bool) -> Self {
        self.focus = enabled;
        self
    }

    /// Return true when the second endpoint is confirmed, even for the same range.
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let value = *self.value;
        ui.local(
            || Draft::new(value, self.initial),
            |draft, ui| {
                if draft.bound != value || self.focus {
                    *draft = Draft::new(value, self.initial);
                }
                let base = draft.calendar.month();
                let mut chosen = false;
                row().gap(20.).show(ui, |ui| {
                    for index in 0..self.months {
                        let Some(month) = base.checked_add_months(index as i32) else {
                            break;
                        };
                        let mut page = draft.calendar;
                        page.set_month(month);
                        let response = ui.keyed(index, |ui| {
                            calendar(&mut page)
                                .request_focus(self.focus && index == 0)
                                .reset_cursor(self.focus)
                                .show(ui)
                        });
                        if response.day_selected {
                            if let Some((a, Some(b))) = page.selected_range() {
                                let range = Some(DateRange::new(a, b));
                                draft.bound = range;
                                *self.value = range;
                                chosen = true;
                            }
                            draft.calendar = page;
                            draft.calendar.set_month(base);
                        } else if page.month() != month {
                            let delta = if page.month() < month {
                                -(self.months as i32)
                            } else {
                                self.months as i32
                            };
                            if let Some(next) = base.checked_add_months(delta) {
                                draft.calendar.set_month(next);
                            }
                        }
                    }
                });
                chosen
            },
        )
    }
}

#[must_use]
pub struct DateRangeInput<'a> {
    label: &'a str,
    value: &'a mut Option<DateRange>,
    initial: CalendarDate,
    width: Length,
}

pub fn date_range_input<'a>(
    label: &'a str,
    value: &'a mut Option<DateRange>,
    initial: CalendarDate,
) -> DateRangeInput<'a> {
    DateRangeInput {
        label,
        value,
        initial,
        width: Length::Auto,
    }
}

impl DateRangeInput<'_> {
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        ui.local(
            || false,
            |open, ui| {
                let old = *self.value;
                let locale = ui.localizer();
                let title = match old {
                    Some(r) => format!(
                        "{} – {}",
                        locale.short_date(r.first),
                        locale.short_date(r.last)
                    ),
                    None => locale.text("choose-dates", "Choose dates").into_owned(),
                };
                let (anchor, clicked) =
                    date_trigger(ui, self.label, &title, None, self.width, *open);
                let opened = clicked && !*open;
                if clicked {
                    *open = opened;
                    ui.request_rebuild();
                }
                let spacing = f32::from(ui.theme().metrics.spacing);
                let padding = spacing * 6. + 2.;
                let two = month_width(ui) * 2. + 20. + padding;
                let months = if ui.viewport_width() >= two + 16. {
                    2
                } else {
                    1
                };
                let width = if months == 2 {
                    two
                } else {
                    month_width(ui) + padding
                };
                Portal {
                    label: self.label,
                    place: Placement {
                        anchor,
                        target: None,
                        direction: ui.env::<Direction>().copied().unwrap_or_default(),
                        points: [
                            plico::AttachmentPoint::BottomStart,
                            plico::AttachmentPoint::TopStart,
                        ],
                        width: Some(width),
                        height_limit: f32::INFINITY,
                        gap: spacing,
                        margin: 8.,
                    },
                    role: SemanticRole::Dialog,
                    motion: plico::Motion::Quick,
                    keyboard: None,
                }
                .show(ui, open, |ui| {
                    let chosen = range_calendar(self.value, self.initial)
                        .months(months)
                        .request_focus(opened)
                        .show(ui);
                    ((), chosen)
                });
                old != *self.value
            },
        )
    }
}
