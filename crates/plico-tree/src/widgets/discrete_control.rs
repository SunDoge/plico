//! Discrete numeric controls adapted from MyGO ui/indicators.go (e577a4d7, MIT).

use std::{ops::RangeInclusive, time::Duration};

use kurbo::{Point, Rect};
use plico::{Direction, NumericRange};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent,
};

use crate::{
    style::{BoxStyle, FlexDirection, Length},
    ui::Ui,
    widget::{
        AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Size,
        Widget, WidgetSpec,
    },
};

mod face;
use face::Face;

const HOLD_DELAY: Duration = Duration::from_millis(400);
const REPEAT: Duration = Duration::from_millis(80);

struct Hold {
    action: u8,
    next: Duration,
}

struct DiscreteControl {
    label: String,
    style: BoxStyle,
    face: Face,
    range: NumericRange,
    rtl: bool,
    hovered: Option<u8>,
    pointer_focus: bool,
    pressed: Option<u8>,
    hold: Option<Hold>,
    pending: Option<f64>,
}

impl DiscreteControl {
    fn queue(&mut self, value: f64) -> EventResult {
        let next = self.range.normalize_stepper(value);
        if next == self.pending.unwrap_or(self.range.value) {
            EventResult::HANDLED
        } else {
            self.pending = Some(next);
            EventResult::REBUILD
        }
    }

    fn step(&mut self, up: bool) -> EventResult {
        self.queue(self.stepped(up, 1.))
    }

    fn stepped(&self, up: bool, count: f64) -> f64 {
        let delta = self.range.step * count;
        self.pending.unwrap_or(self.range.value) + if up { delta } else { -delta }
    }

    fn update_hold(&mut self, time: Duration) -> Option<Duration> {
        let hold = self.hold.as_mut()?;
        let up = hold.action == 1;
        let next = hold.next;
        if time >= next {
            let missed = time.saturating_sub(next).as_millis() / REPEAT.as_millis();
            let due = u32::try_from(missed + 1).unwrap_or(u32::MAX);
            hold.next = next.saturating_add(REPEAT.saturating_mul(due));
            self.queue(self.stepped(up, f64::from(due)));
        }
        let value = self.pending.unwrap_or(self.range.value);
        self.hold.as_ref().and_then(|hold| {
            (self.range.normalize_stepper(self.stepped(up, 1.)) != value).then_some(hold.next)
        })
    }

    fn pointer(
        &mut self,
        cx: &mut EventCx<'_>,
        event: &plico_renderer::PointerEvent,
    ) -> EventResult {
        let rect = cx.rect();
        let position = Point::new(event.position.x - rect.x0, event.position.y - rect.y0);
        let bounds = Rect::ZERO.with_size(rect.size());
        let action = self.face.hit(bounds, position, self.rtl);
        let hover = self.hovered != action;
        self.hovered = action;
        let mut result = match event.phase {
            PointerPhase::Down if event.button == Some(PointerButton::Primary) => {
                self.pressed = action;
                self.pointer_focus = true;
                if let (Face::Stepper, Some(action)) = (self.face, action) {
                    self.hold = Some(Hold {
                        action,
                        next: cx.now().saturating_add(HOLD_DELAY),
                    });
                    self.step(action == 1);
                    EventResult::REBUILD
                } else {
                    EventResult::HANDLED
                }
            }
            PointerPhase::Move => {
                if self.pressed != action && self.hold.take().is_some() {
                    return EventResult::REBUILD;
                }
                EventResult::IGNORED
            }
            PointerPhase::Up => {
                let pressed = self.pressed.take();
                let held = self.hold.take().is_some();
                if let (Face::Rating { .. }, Some(action), Some(pressed)) =
                    (self.face, action, pressed)
                    && action == pressed
                {
                    let value = f64::from(action);
                    self.queue(if value == self.range.value { 0. } else { value })
                } else if held {
                    EventResult::REBUILD
                } else {
                    EventResult::HANDLED
                }
            }
            PointerPhase::Cancel | PointerPhase::Leave => {
                self.pressed = None;
                self.hovered = None;
                if self.hold.take().is_some() {
                    EventResult::REBUILD
                } else {
                    EventResult::HANDLED
                }
            }
            _ => EventResult::IGNORED,
        };
        result.request_paint |= hover || !matches!(event.phase, PointerPhase::Move);
        result
    }
}

impl Widget for DiscreteControl {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Row)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_changed(&mut self, focused: bool) -> DirtyFlags {
        self.pointer_focus = false;
        if !focused {
            self.hold = None;
            self.pressed = None;
        }
        DirtyFlags::PAINT
    }

    fn interactive(&self) -> bool {
        true
    }

    fn focus_ring_outset(&self) -> f64 {
        2.75
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        Some(crate::CursorStyle::Pointer)
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.style
            .resolve_size(constraints, constraints.min.width, constraints.min.height)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        self.face.paint(cx, scene, self);
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Pointer(event) => self.pointer(cx, event),
            UiEvent::Key(event)
                if cx.focused() && event.phase == KeyPhase::Down && event.modifiers.is_empty() =>
            {
                let mut result = match event.key.as_str() {
                    "ArrowUp" => self.step(true),
                    "ArrowDown" => self.step(false),
                    "ArrowRight" => self.step(!self.rtl),
                    "ArrowLeft" => self.step(self.rtl),
                    "Home" => self.queue(self.range.min),
                    "End" => self.queue(self.range.max),
                    _ => EventResult::IGNORED,
                };
                if result.handled && std::mem::take(&mut self.pointer_focus) {
                    result.request_paint = true;
                }
                result
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = match self.face {
            Face::Rating { .. } => SemanticRole::Slider,
            Face::Stepper => SemanticRole::SpinButton,
        };
        node.label = Some(self.label.clone());
        node.numeric_value = Some(self.range.value);
        node.min_numeric_value = Some(self.range.min);
        node.max_numeric_value = Some(self.range.max);
        node.numeric_value_step = Some(self.range.step);
    }

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        if value.is_finite() {
            self.queue(value)
        } else {
            EventResult::IGNORED
        }
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        self.step(increase)
    }

    crate::impl_widget_any!();
}

struct Spec<'a> {
    label: &'a str,
    face: Face,
    style: BoxStyle,
    range: NumericRange,
    value: &'a mut f64,
    rtl: bool,
    time: Duration,
}

impl WidgetSpec for Spec<'_> {
    type Widget = DiscreteControl;
    type Response = (bool, Option<Duration>);

    fn mount(self) -> (Self::Widget, Self::Response) {
        let changed = *self.value != self.range.value;
        *self.value = self.range.value;
        (
            DiscreteControl {
                label: self.label.into(),
                style: self.style,
                face: self.face,
                range: self.range,
                rtl: self.rtl,
                hovered: None,
                pointer_focus: false,
                pressed: None,
                hold: None,
                pending: None,
            },
            (changed, None),
        )
    }

    fn update(mut self, widget: &mut DiscreteControl) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.face != self.face || widget.rtl != self.rtl {
            widget.face = self.face;
            widget.rtl = self.rtl;
            widget.hovered = None;
            widget.pressed = None;
            widget.hold = None;
            dirty |= DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        let before = *self.value;
        if let Some(next) = widget.pending.take() {
            self.range.value = self.range.normalize_stepper(next);
        }
        if (widget.range.min, widget.range.max, widget.range.step)
            != (self.range.min, self.range.max, self.range.step)
        {
            widget.hold = None;
        }
        let last = std::mem::replace(&mut widget.range, self.range);
        let deadline = widget.update_hold(self.time);
        if let Some(next) = widget.pending.take() {
            widget.range.value = next;
        }
        *self.value = widget.range.value;
        if last != widget.range {
            dirty |= DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        if widget.label != self.label {
            self.label.clone_into(&mut widget.label);
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, (before != *self.value, deadline))
    }
}

fn show(ui: &mut Ui<'_>, label: &str, value: &mut f64, range: NumericRange, face: Face) -> bool {
    let metrics = ui.theme().metrics;
    let size = face.size(metrics);
    let style = BoxStyle {
        width: Length::Px(size.width),
        height: Length::Px(size.height),
        radius: f32::from(metrics.radius),
        shrink: 0.,
        ..BoxStyle::default()
    };
    let spec = Spec {
        label,
        face,
        style,
        range,
        value,
        rtl: ui.env::<Direction>() == Some(&Direction::Rtl),
        time: ui.now(),
    };
    let (_, (changed, deadline)) = ui.widget(spec);
    if let Some(deadline) = deadline {
        ui.request_rebuild_at(deadline);
    }
    changed
}

/// A row of vector stars exposed as one named slider. Selecting its current star clears it.

pub fn rating(ui: &mut Ui<'_>, label: &str, value: &mut usize, max: u8) -> bool {
    let metrics = ui.theme().metrics;
    let face = Face::Rating {
        count: max,
        side: f64::from(metrics.font_size) * 1.25,
        gap: f64::from(metrics.spacing) * 0.5,
        unstyled: false,
    };
    show_rating(ui, label, value, max, face)
}

/// A rating hit region for caller-drawn stars with evenly sized cells.

pub fn rating_base(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut usize,
    max: u8,
    cell_size: f32,
) -> bool {
    let face = Face::Rating {
        count: max,
        side: f64::from(cell_size.max(1.)),
        gap: 0.,
        unstyled: true,
    };
    show_rating(ui, label, value, max, face)
}

fn show_rating(ui: &mut Ui<'_>, label: &str, value: &mut usize, max: u8, face: Face) -> bool {
    let mut numeric = (*value).min(usize::from(max)) as f64;
    let range = range(numeric, 0. ..=f64::from(max), 1.);
    show(ui, label, &mut numeric, range, face);
    let previous = std::mem::replace(value, numeric as usize);
    previous != *value
}

/// A pair of step arrows with one keyboard focus stop and held-pointer repetition.

pub fn stepper(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut f64,
    bounds: RangeInclusive<f64>,
    step: f64,
) -> bool {
    let range = range(*value, bounds, step);
    show(ui, label, value, range, Face::Stepper)
}

fn range(value: f64, bounds: RangeInclusive<f64>, step: f64) -> NumericRange {
    let start = if bounds.start().is_finite() {
        *bounds.start()
    } else {
        0.
    };
    let end = if bounds.end().is_finite() && (*bounds.end() - start).is_finite() {
        *bounds.end()
    } else {
        start
    };
    let min = start.min(end);
    let max = start.max(end);
    NumericRange {
        min,
        max,
        value: if value.is_finite() {
            value.clamp(min, max)
        } else {
            min
        },
        step: if step.is_finite() { step.abs() } else { 0. },
        high: None,
        vertical: false,
        reversed: false,
    }
}
