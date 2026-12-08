use plico_renderer::{PointerEvent, PointerPhase};

use crate::EventCx;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DragPosition {
    pub x: f32,
    pub released: bool,
}

#[derive(Default)]
pub(super) struct HorizontalDrag {
    origin: kurbo::Point,
    position: Option<DragPosition>,
    rejected: bool,
}

impl HorizontalDrag {
    pub(super) fn start(&mut self, event: &PointerEvent) {
        *self = Self {
            origin: (event.position.x, event.position.y).into(),
            ..Self::default()
        };
    }

    pub(super) fn sample(&mut self, cx: &EventCx<'_>, event: &PointerEvent) -> bool {
        if self.rejected {
            return false;
        }
        let dx = (event.position.x - self.origin.x).abs();
        let dy = (event.position.y - self.origin.y).abs();
        if self.position.is_none() {
            if dy >= 4. && dy > dx {
                self.rejected = true;
                return false;
            }
            if dx < 4. {
                return false;
            }
        }
        self.position = Some(DragPosition {
            x: (event.position.x - cx.rect().x0) as f32,
            released: event.phase == PointerPhase::Up,
        });
        true
    }

    pub(super) fn position(&self) -> Option<DragPosition> {
        self.position
    }

    pub(super) fn clear(&mut self) -> bool {
        self.position.take().is_some()
    }
}
