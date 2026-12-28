use crate::widget::prelude::*;
use plico::NumericRange;

use crate::widgets::slider_track::{ThumbMotion, paint_thumb};

use super::{Pending, RangeWidget, Track};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Endpoint {
    Low,
    High,
}

impl Endpoint {
    pub const ALL: [Self; 2] = [Self::Low, Self::High];

    pub fn value(self, range: NumericRange) -> f64 {
        match self {
            Self::Low => range.value,
            Self::High => range.high.unwrap_or(range.value),
        }
    }

    fn limits(self, range: NumericRange) -> (f64, f64) {
        match self {
            Self::Low => (range.min, Self::High.value(range)),
            Self::High => (range.value, range.max),
        }
    }

    fn constrained(self, range: NumericRange, value: f64) -> f64 {
        let (min, max) = self.limits(range);
        range.snap_to_grid(value.clamp(min, max)).clamp(min, max)
    }

    pub fn apply(self, range: &mut NumericRange, value: f64) {
        let value = self.constrained(*range, value);
        match self {
            Self::Low => range.value = value,
            Self::High => range.high = Some(value),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Drag {
    Idle,
    Overlap { start: f64, offset: f64 },
    Thumb { endpoint: Endpoint, offset: f64 },
}

impl Drag {
    pub(super) fn held(self) -> Option<Endpoint> {
        match self {
            Self::Idle => None,
            Self::Overlap { .. } => Some(Endpoint::High),
            Self::Thumb { endpoint, .. } => Some(endpoint),
        }
    }
}

impl RangeWidget {
    pub(super) fn drag_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        let track = Track::new(cx.rect(), self.range);
        let axis = track.offset(ev.position.x, ev.position.y);
        let low = track.position(self.range.fraction());
        let high = track.position(self.range.fraction_of(Endpoint::High.value(self.range)));
        match ev.phase {
            PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                let endpoint =
                    if (axis - low).abs() < (axis - high).abs() || (low == high && axis < low) {
                        Endpoint::Low
                    } else {
                        Endpoint::High
                    };
                let center = track.position(self.range.fraction_of(endpoint.value(self.range)));
                let on_thumb = (axis - center).abs() <= track.inset;
                if low == high && on_thumb {
                    self.drag = Drag::Overlap {
                        start: axis,
                        offset: axis - center,
                    };
                    return EventResult::HANDLED;
                }
                let offset = if on_thumb { axis - center } else { 0. };
                self.drag = Drag::Thumb { endpoint, offset };
                self.move_thumb(cx, &track, endpoint, axis - offset)
            }
            PointerPhase::Move | PointerPhase::Up => {
                let result = match self.drag {
                    Drag::Idle => EventResult::IGNORED,
                    Drag::Overlap { start, offset } => {
                        let candidate = self.range.snap_to_grid(
                            self.range.value_at_fraction(track.fraction(axis - offset)),
                        );
                        let endpoint = if axis < start && candidate < self.range.value {
                            Some(Endpoint::Low)
                        } else if axis > start && candidate > self.range.value {
                            Some(Endpoint::High)
                        } else {
                            None
                        };
                        if let Some(endpoint) = endpoint {
                            self.drag = Drag::Thumb { endpoint, offset };
                            self.move_thumb(cx, &track, endpoint, axis - offset)
                        } else {
                            EventResult::HANDLED
                        }
                    }
                    Drag::Thumb { endpoint, offset } => {
                        self.move_thumb(cx, &track, endpoint, axis - offset)
                    }
                };
                if ev.phase == PointerPhase::Up {
                    self.drag = Drag::Idle;
                }
                result
            }
            PointerPhase::Cancel => {
                self.drag = Drag::Idle;
                EventResult::HANDLED
            }
            _ => EventResult::IGNORED,
        }
    }

    fn move_thumb(
        &self,
        cx: &mut EventCx<'_>,
        track: &Track,
        endpoint: Endpoint,
        axis: f64,
    ) -> EventResult {
        if let Some(thumbs) = self.thumbs {
            cx.focus_node(thumbs[endpoint as usize]);
        }
        let raw = self.range.value_at_fraction(track.fraction(axis));
        let value = endpoint.constrained(self.range, raw);
        if value == endpoint.value(self.range) {
            return EventResult::HANDLED;
        }
        self.pending.set(Some((endpoint, value)));
        EventResult::REBUILD
    }
}

pub(super) struct ThumbSpec<'a> {
    pub(super) label: &'a str,
    pub(super) range: NumericRange,
    pub(super) pending: Pending,
    pub(super) endpoint: Endpoint,
    pub(super) disabled: bool,
    pub(super) held: bool,
}

pub(super) struct Thumb {
    label: String,
    range: NumericRange,
    pending: Pending,
    endpoint: Endpoint,
    disabled: bool,
    held: bool,
    motion: ThumbMotion,
}

impl Widget for Thumb {
    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.min
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        let held = self.motion.sample(self.held, cx);
        paint_thumb(
            cx,
            scene,
            rect.center(),
            (rect.width() * 0.5 - 0.75).max(0.),
            held,
        );
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        let suffix = match self.endpoint {
            Endpoint::Low => "minimum",
            Endpoint::High => "maximum",
        };
        node.role = SemanticRole::Slider;
        node.label = Some(format!("{} {suffix}", self.label));
        node.set_numeric_range(
            self.endpoint.value(self.range),
            self.range.min..=self.range.max,
            Some(self.range.increment()),
        );
        node.disabled = self.disabled;
    }

    fn set_numeric_value(&mut self, raw: f64) -> EventResult {
        if self.disabled || !raw.is_finite() {
            return EventResult::IGNORED;
        }
        let value = self.endpoint.constrained(self.range, raw);
        if self.endpoint.value(self.range) == value {
            return EventResult::HANDLED;
        }
        self.pending.set(Some((self.endpoint, value)));
        EventResult::REBUILD
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        let step = self.range.increment();
        let delta = if increase { step } else { -step };
        self.set_numeric_value(self.endpoint.value(self.range) + delta)
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Key(key) = event else {
            return EventResult::IGNORED;
        };
        if !cx.focused() || !key.is_plain_press() {
            return EventResult::IGNORED;
        }
        // set_numeric_value clamps Home/End to the other thumb as well.
        crate::widgets::discrete_control::adjust(&key.key, self.range, false, self)
    }
}

impl WidgetSpec for ThumbSpec<'_> {
    type Widget = Thumb;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        Some(Key::of(self.endpoint))
    }

    fn mount(self) -> (Thumb, ()) {
        (
            Thumb {
                label: self.label.into(),
                range: self.range,
                pending: self.pending,
                endpoint: self.endpoint,
                disabled: self.disabled,
                held: self.held,
                motion: ThumbMotion::default(),
            },
            (),
        )
    }

    fn update(self, thumb: &mut Thumb) -> (DirtyFlags, ()) {
        let mut dirty = update_fields!(thumb,self, ACCESS => range,disabled);
        dirty |= update_fields!(thumb,self, PAINT => held);
        dirty.update_text(
            &mut thumb.label,
            Cow::Borrowed(self.label),
            DirtyFlags::ACCESS,
        );
        (dirty, ())
    }
}
