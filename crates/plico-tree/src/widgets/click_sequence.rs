use std::time::Duration;

use plico_renderer::{
    MultiClickSettings, PointerEvent,
    platform::event::{Point, PointerId, PointerType},
};

#[derive(Default)]
pub(crate) struct ClickSequence(Option<Press>);

struct Press {
    id: PointerId,
    kind: PointerType,
    point: Point,
    at: Duration,
    count: u8,
}

impl ClickSequence {
    pub(crate) fn press(
        &mut self,
        event: &PointerEvent,
        now: Duration,
        settings: MultiClickSettings,
    ) -> u8 {
        let previous = self.0.as_ref().filter(|press| {
            press.kind == event.properties.pointer_type
                && (press.id == event.properties.id
                    || (event.properties.primary && press.kind == PointerType::Touch))
                && settings.accepts(press.point, event.position, now.saturating_sub(press.at))
        });
        let count = previous.map_or(1, |press| press.count % 3 + 1);
        self.0 = Some(Press {
            id: event.properties.id,
            kind: event.properties.pointer_type,
            point: event.position,
            at: now,
            count,
        });
        count
    }

    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }
}
