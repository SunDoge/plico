use crate::UiContext;
use std::time::Duration;

#[derive(Clone, Copy)]
struct Swipe {
    start: [f32; 2],
    previous: [f32; 2],
    previous_time: Duration,
    velocity_x: f32,
    origin: f32,
    paging: bool,
}

/// Gesture and settling state for an infinitely wrapping horizontal carousel.
/// Layouts can place repeated slots using `position` and resolve their items with `index_at`.
pub struct CarouselMotion {
    count: usize,
    selected: i32,
    position: f32,
    swipe: Option<Swipe>,
    last: Option<Duration>,
}

impl CarouselMotion {
    pub fn new(count: usize) -> Self {
        Self {
            count: count.min(i32::MAX as usize),
            selected: 0,
            position: 0.,
            swipe: None,
            last: None,
        }
    }

    pub fn item_count(&self) -> usize {
        self.count
    }

    /// Rebase the current slot when the item count changes, keeping its old index when possible.
    pub fn set_item_count(&mut self, count: usize) {
        let count = count.min(i32::MAX as usize);
        if self.count == count {
            return;
        }
        let page = self.position.round();
        let index = self.index_at(page as i32).unwrap_or(0);
        let index = index.min(count.saturating_sub(1));
        let fraction = if count > 1 { self.position - page } else { 0. };
        self.count = count;
        self.position = index as f32 + fraction;
        self.selected = index as i32;
        self.swipe = None;
    }

    /// The fractional slot at the center of the viewport.
    pub fn position(&self) -> f32 {
        self.position
    }

    /// Position at the start of a held pointer. Available before horizontal intent is resolved.
    pub fn drag_origin(&self) -> Option<f32> {
        self.swipe.map(|swipe| swipe.origin)
    }

    /// Resolve a repeated slot, including negative slots, to an item index.
    pub fn index_at(&self, slot: i32) -> Option<usize> {
        (self.count != 0).then(|| slot.rem_euclid(self.count as i32) as usize)
    }

    /// The item at the current snap target.
    pub fn selected_index(&self) -> Option<usize> {
        self.index_at(self.selected)
    }

    /// Find the nearest repeated slot for an item.
    pub fn nearest_slot(&self, index: usize) -> Option<i32> {
        (index < self.count).then(|| {
            let cycle = ((self.position - index as f32) / self.count as f32).round() as i64;
            let slot = cycle * self.count as i64 + index as i64;
            slot.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
        })
    }

    /// Set the closest copy of an item as the snap target.
    pub fn select(&mut self, index: usize) {
        if let Some(slot) = self.nearest_slot(index) {
            self.selected = slot;
        }
    }

    pub fn is_animating(&self) -> bool {
        self.position != self.selected as f32
    }

    /// Use the host clock and request another frame while settling.
    pub fn update(&mut self, cx: &mut UiContext, pointer: Option<[f32; 2]>, pitch: f32) {
        self.advance(
            cx.now(),
            pointer,
            pitch,
            cx.display_preferences().reduce_motion,
        );
        if self.swipe.is_none() && self.is_animating() {
            cx.request_animation_frame();
        }
    }

    /// Sample the held pointer in logical pixels and release with `None`. Pitch is the
    /// distance between slot centers. Reduced motion keeps direct manipulation and snaps on release.
    pub fn advance(&mut self, now: Duration, pointer: Option<[f32; 2]>, pitch: f32, reduced: bool) {
        if self.count <= 1 || !pitch.is_finite() || pitch < 1. {
            self.swipe = None;
            self.position = self.selected as f32;
            self.last = None;
            return;
        }
        let pointer = pointer.filter(|point| point.iter().all(|value| value.is_finite()));
        let dt = self
            .last
            .replace(now)
            .map_or(0., |last| now.saturating_sub(last).as_secs_f32().min(0.05));
        if let Some(point) = pointer {
            let swipe = self.swipe.get_or_insert(Swipe {
                start: point,
                previous: point,
                previous_time: now,
                velocity_x: 0.,
                origin: self.position,
                paging: false,
            });
            let dx = point[0] - swipe.start[0];
            let dy = point[1] - swipe.start[1];
            swipe.paging |= dx.abs() > 10. && dx.abs() > dy.abs() * 1.15;
            let moved = point != swipe.previous;
            if moved && now > swipe.previous_time {
                let interval = (now - swipe.previous_time).as_secs_f32();
                swipe.velocity_x = ((point[0] - swipe.previous[0]) / interval).clamp(-2400., 2400.);
            }
            if moved {
                swipe.previous = point;
                swipe.previous_time = now;
            }
            if swipe.paging {
                self.position = swipe.origin - dx / pitch;
            }
        } else {
            if let Some(swipe) = self.swipe.take().filter(|s| s.paging) {
                let speed = if now.saturating_sub(swipe.previous_time) < Duration::from_millis(100)
                {
                    swipe.velocity_x
                } else {
                    0.
                };
                let delta = (swipe.start[0] - swipe.previous[0] - speed * 0.15) / pitch;
                let pages = if delta.abs() >= 0.22 {
                    delta.signum() * delta.abs().round().max(1.)
                } else {
                    0.
                };
                self.selected = (swipe.origin.round() + pages) as i32;
            }
            let target = self.selected as f32;
            if reduced || (target - self.position).abs() < 0.001 {
                self.position = target;
            } else {
                self.position += (target - self.position) * (1. - (-dt * 15.).exp());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swiping_wraps_both_ends() {
        let mut carousel = CarouselMotion::new(4);
        carousel.advance(Duration::ZERO, Some([200., 0.]), 167.2, false);
        carousel.advance(Duration::from_millis(100), Some([320., 15.]), 167.2, false);
        assert!(carousel.position() < -0.5);
        carousel.advance(Duration::from_millis(220), None, 167.2, true);
        assert_eq!(carousel.selected_index(), Some(3));
        assert_eq!(carousel.nearest_slot(3), Some(-1));
        carousel.advance(Duration::from_millis(240), Some([320., 15.]), 167.2, false);
        carousel.advance(Duration::from_millis(340), Some([200., 0.]), 167.2, false);
        carousel.advance(Duration::from_millis(460), None, 167.2, true);
        assert_eq!(carousel.selected_index(), Some(0));
        assert_eq!(carousel.position(), 0.);
    }

    #[test]
    fn vertical_intent_keeps_the_current_item() {
        let mut carousel = CarouselMotion::new(4);
        carousel.advance(Duration::ZERO, Some([20., 0.]), 100., false);
        carousel.advance(Duration::from_millis(20), Some([70., 115.]), 100., false);
        carousel.advance(Duration::from_millis(35), None, 100., false);
        assert_eq!(carousel.position(), 0.);
        assert!(!carousel.is_animating());
    }

    #[test]
    fn item_count_changes_rebase_a_wrapped_target() {
        let mut carousel = CarouselMotion::new(4);
        carousel.select(3);
        carousel.advance(Duration::ZERO, None, 100., true);
        assert_eq!(carousel.position(), -1.);
        carousel.set_item_count(5);
        assert_eq!(carousel.position(), 3.);
        assert_eq!(carousel.selected_index(), Some(3));
        carousel.set_item_count(0);
        assert_eq!(carousel.selected_index(), None);
        assert_eq!(carousel.nearest_slot(0), None);
        carousel.set_item_count(1);
        carousel.advance(Duration::ZERO, Some([50., 0.]), 100., false);
        assert_eq!(carousel.selected_index(), Some(0));
        assert_eq!(carousel.drag_origin(), None);
    }
}
