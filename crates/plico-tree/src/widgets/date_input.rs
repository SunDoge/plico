//! Date field with an attached browse calendar, following MyGO ui/date.go.

use std::{borrow::Cow, rc::Rc};

use plico::{
    AttachmentPoint, CalendarDate, CalendarState, Direction, Localizer, Motion, WeekStart,
};
use plico_renderer::{SemanticPopup, SemanticRole};

use super::{
    CanvasFrame,
    calendar::{calendar, month_width},
    canvas,
    field_frame::choice_trigger,
    popup::{Placement, Portal},
    text,
};
use crate::{Color, Length, Ui};

#[must_use = "call .show(ui) to render"]
pub struct DateInput<'a> {
    label: Cow<'a, str>,
    date: &'a mut CalendarDate,
    caption: Option<Cow<'a, str>>,
    locale: Option<&'a dyn Localizer>,
    week_start: Option<WeekStart>,
    width: Length,
    close_on_same_date: bool,
}

pub fn date_input<'a>(label: impl Into<Cow<'a, str>>, date: &'a mut CalendarDate) -> DateInput<'a> {
    DateInput {
        label: label.into(),
        date,
        caption: None,
        locale: None,
        week_start: None,
        width: Length::Auto,
        close_on_same_date: true,
    }
}

struct State {
    last: CalendarDate,
    calendar: CalendarState,
    open: bool,
}

impl State {
    fn new(date: CalendarDate) -> Self {
        Self {
            last: date,
            calendar: CalendarState::new(date).with_selected(date),
            open: false,
        }
    }

    fn reset_calendar(&mut self, date: CalendarDate) {
        self.last = date;
        self.calendar = CalendarState::new(date).with_selected(date);
    }
}

impl<'a> DateInput<'a> {
    /// Display a compact application caption. The control still exposes its full date value.
    pub fn caption(mut self, value: impl Into<Cow<'a, str>>) -> Self {
        self.caption = Some(value.into());
        self
    }

    pub fn locale(mut self, locale: &'a dyn Localizer) -> Self {
        self.locale = Some(locale);
        self
    }

    pub fn week_start(mut self, week_start: WeekStart) -> Self {
        self.week_start = Some(week_start);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Set whether confirming the current value dismisses the calendar.
    pub fn close_on_same_date(mut self, close: bool) -> Self {
        self.close_on_same_date = close;
        self
    }

    /// Returns true when the selected date changed.
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let day = *self.date;
        ui.local(|| State::new(day), |state, ui| self.declare(ui, state))
    }

    fn declare(self, ui: &mut Ui<'_>, state: &mut State) -> bool {
        let date = *self.date;
        if date != state.last {
            state.reset_calendar(date);
        }
        let inherited = ui.env::<Rc<dyn Localizer>>().cloned();
        let locale = self
            .locale
            .or(inherited.as_deref())
            .unwrap_or_else(|| plico::english());
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let value = locale.short_date(date);
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let (anchor, clicked) = date_trigger(
            ui,
            &self.label,
            &value,
            self.caption.as_deref(),
            self.width,
            state.open,
        );
        let opened = clicked && !state.open;
        if clicked {
            state.open = opened;
            if opened {
                state.reset_calendar(date);
            }
            ui.request_rebuild();
        }
        let popup = Portal {
            label: self.label.as_ref(),
            place: Placement {
                anchor,
                target: None,
                direction,
                points: [AttachmentPoint::BottomStart, AttachmentPoint::TopStart],
                width: Some(month_width(ui) + spacing * 6. + 2.),
                height_limit: f32::INFINITY,
                gap: spacing,
                margin: 8.,
            },
            role: SemanticRole::Dialog,
            motion: Motion::Quick,
            keyboard: None,
        };
        let picked = popup
            .show(ui, &mut state.open, |ui| {
                let response = calendar(&mut state.calendar)
                    .locale(locale)
                    .week_start(self.week_start.unwrap_or_else(|| locale.week_start()))
                    .browse(true)
                    .request_focus(opened)
                    .reset_cursor(opened)
                    .show(ui);
                let close = response.changed || (response.day_selected && self.close_on_same_date);
                (response.day_selected, close)
            })
            .unwrap_or(false);
        if picked && let Some(day) = state.calendar.selected() {
            *self.date = day;
            state.last = day;
        }
        *self.date != date
    }
}

pub(super) fn date_trigger(
    ui: &mut Ui<'_>,
    label: &str,
    value: &str,
    caption: Option<&str>,
    width: Length,
    open: bool,
) -> (crate::NodeId, bool) {
    let direction = ui.env::<Direction>().copied().unwrap_or_default();
    let metrics = ui.theme().metrics;
    let spacing = f32::from(metrics.spacing);
    let button = choice_trigger(label, metrics)
        .aria_value(value)
        .popup(SemanticPopup::Dialog, open)
        .gap(spacing * 2.)
        .width(width);
    let button = if caption.is_none() {
        button.min_width(spacing * 32.5)
    } else {
        button
    };
    let (anchor, response) = button.show_children_id(ui, |ui| {
        if caption.is_none() && direction == Direction::Rtl {
            calendar_icon(ui, spacing * 3.5);
        }
        text(caption.unwrap_or(value))
            .grow(1.)
            .ellipsis(true)
            .semantic_hidden()
            .show(ui);
        if caption.is_none() && direction == Direction::Ltr {
            calendar_icon(ui, spacing * 3.5);
        }
    });
    (anchor, response.clicked())
}

fn calendar_icon(ui: &mut Ui<'_>, size: f32) {
    canvas(size, draw_calendar_icon)
        .size(size, size)
        .shrink(0.)
        .show(ui);
}

fn draw_calendar_icon(size: &f32, _: CanvasFrame, drawing: &mut plico::drawing::Drawing) -> bool {
    use kurbo::{Rect, RoundedRect, Shape};
    let size = f64::from(*size);
    if size > 3. {
        let page = RoundedRect::new(1., 2., size - 1., size - 1., 2.);
        let header = Rect::new(1., 5., size - 1., 6.2);
        drawing.stroke(page.to_path(0.1), Color::Muted, 1.2);
        drawing.fill(header.to_path(0.1), Color::Muted);
    }
    false
}
