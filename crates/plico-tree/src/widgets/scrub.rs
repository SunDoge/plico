//! Label dragging, following MyGO ui/scrub.go @ 492277acc (licenses/mygo-MIT.txt).
use crate::{DirtyFlags, EventCx, EventResult, Ui, Widget, WidgetSpec, style::BoxStyle};
use plico::{CursorStyle, Direction, NumberFormat};
use plico_renderer::{PointerButton, PointerId, PointerPhase, PointerType, UiEvent};
use std::ops::RangeInclusive;

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct ScrubResponse {
    pub dragging: bool,
    pub changed: bool,
    /// One undo entry per completed drag. Cancellation restores the initial value.
    pub committed: Option<(f64, f64)>,
}

#[must_use]
pub struct ScrubArea<'a> {
    value: &'a mut f64,
    options: Options,
    style: BoxStyle,
}

#[derive(Clone, Copy)]
struct Options {
    format: Option<NumberFormat>,
    pixels: f64,
    vertical: bool,
    rtl: bool,
}

/// Drag a label to adjust the same scalar as an adjacent number input.
pub fn scrub_area(value: &mut f64, range: RangeInclusive<f64>, step: f64) -> ScrubArea<'_> {
    ScrubArea {
        value,
        options: Options {
            format: NumberFormat::new(*range.start(), *range.end(), step),
            vertical: false,
            rtl: false,
            pixels: 2.,
        },
        style: BoxStyle::default(),
    }
}

impl ScrubArea<'_> {
    crate::impl_box_style_methods!(style);

    pub fn vertical(mut self, enabled: bool) -> Self {
        self.options.vertical = enabled;
        self
    }
    pub fn pixels_per_step(mut self, px: f64) -> Self {
        if px.is_finite() && px > 0. {
            self.options.pixels = px;
        }
        self
    }
    pub fn show(mut self, ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>)) -> ScrubResponse {
        self.options.rtl = ui.env::<Direction>() == Some(&Direction::Rtl);
        let (_, response, ()) = ui.container(self, children);
        response
    }
}

struct Drag {
    id: PointerId,
    last: f64,
    from: f64,
    fraction: f64,
}

pub struct ScrubWidget {
    style: BoxStyle,
    options: Options,
    drag: Option<Drag>,
    value: f64,
    changed: bool,
    committed: Option<(f64, f64)>,
}

impl WidgetSpec for ScrubArea<'_> {
    type Widget = ScrubWidget;
    type Response = ScrubResponse;

    fn mount(self) -> (ScrubWidget, ScrubResponse) {
        (
            ScrubWidget {
                style: self.style,
                options: self.options,
                drag: None,
                value: *self.value,
                changed: false,
                committed: None,
            },
            ScrubResponse::default(),
        )
    }

    fn update(self, w: &mut ScrubWidget) -> (DirtyFlags, ScrubResponse) {
        let dirty = w.style.update(self.style);
        w.options = self.options;
        if !w.interactive() {
            w.drag = None;
            w.changed = false;
            w.committed = None;
        }
        if w.changed {
            *self.value = w.value;
        } else {
            w.value = *self.value;
        }
        (
            dirty,
            ScrubResponse {
                dragging: w.drag.is_some(),
                changed: std::mem::take(&mut w.changed),
                committed: w.committed.take(),
            },
        )
    }
}

impl Widget for ScrubWidget {
    crate::widget::impl_taffy_box_style!(Column, layout);
    crate::widget::impl_paint_children!(style);
    crate::impl_widget_any!();

    fn interactive(&self) -> bool {
        !self.style.disabled && self.options.format.is_some()
    }
    fn pointer_cursor(&self) -> Option<CursorStyle> {
        self.interactive().then_some(if self.options.vertical {
            CursorStyle::NsResize
        } else {
            CursorStyle::EwResize
        })
    }
    fn captured_cursor(&self) -> Option<CursorStyle> {
        self.drag.as_ref().and_then(|_| self.pointer_cursor())
    }
    fn on_event(&mut self, _: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(e) = event else {
            return EventResult::IGNORED;
        };
        let Some(format) = self.options.format.filter(|_| self.interactive()) else {
            return EventResult::IGNORED;
        };
        let at = if self.options.vertical {
            -e.position.y
        } else if self.options.rtl {
            -e.position.x
        } else {
            e.position.x
        };
        let primary = e.button == Some(PointerButton::Primary)
            || (e.properties.pointer_type == PointerType::Touch && e.properties.primary);
        if e.phase == PointerPhase::Down && primary && self.drag.is_none() {
            self.drag = Some(Drag {
                id: e.properties.id,
                from: self.value,
                last: at,
                fraction: 0.,
            });
            return EventResult::REBUILD;
        }
        let Some(drag) = self.drag.as_mut().filter(|d| d.id == e.properties.id) else {
            return EventResult::IGNORED;
        };
        match e.phase {
            PointerPhase::Move => {
                let fine = e.modifiers.alt();
                let pixels = self.options.pixels * if fine { 10. } else { 1. };
                drag.fraction += (at - drag.last) / pixels;
                drag.last = at;
                let whole = drag.fraction.trunc();
                drag.fraction -= whole;
                let by = if !fine && e.modifiers.shift() {
                    10.
                } else {
                    1.
                };
                let next = format.step(self.value, (whole * by) as i32);
                if whole == 0. || next == self.value {
                    return EventResult::HANDLED;
                }
                self.changed = true;
                self.value = next;
            }
            PointerPhase::Up if primary => {
                self.committed = (self.value != drag.from).then_some((drag.from, self.value));
                self.drag = None;
            }
            PointerPhase::Cancel => {
                self.changed |= self.value != drag.from;
                self.value = drag.from;
                self.drag = None;
            }
            _ => return EventResult::IGNORED,
        }
        EventResult::REBUILD
    }
}
