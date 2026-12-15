//! Retained overlay scrollbar visibility, independent of declaration and layout.

use std::{cell::Cell, time::Duration};

use kurbo::{Point, Rect};

use super::{ScrollAxis, ScrollWidget};
use crate::PaintCx;

const HOLD: Duration = Duration::from_millis(800);
const FADE: Duration = Duration::from_millis(200);

#[derive(Default)]
pub(super) struct BarVisibility {
    pub(super) timed: bool,
    pub(super) shown: Cell<bool>,
    track: Option<ScrollAxis>,
    inside: bool,
    activity: Option<Duration>,
}

impl BarVisibility {
    pub(super) fn reset(&mut self) {
        *self = Self {
            timed: self.timed,
            ..Self::default()
        };
    }

    pub(super) fn reveal(&mut self, now: Duration) {
        self.activity = Some(now);
    }

    /// Current opacity and whether the fade needs another display frame.
    pub(super) fn opacity(&self, cx: &mut PaintCx<'_>, dragging: bool) -> (f32, bool) {
        if !self.timed || dragging || self.track.is_some() {
            return (1., false);
        }
        let Some(activity) = self.activity else {
            return (0., false);
        };
        let now = cx.now();
        let start = activity.saturating_add(HOLD);
        if now < start {
            cx.repaint_at(start);
            return (1., false);
        }
        let age = now.saturating_sub(start);
        if cx.display_preferences().reduce_motion || age >= FADE {
            return (0., false);
        }
        cx.repaint_next_frame();
        let progress = age.as_secs_f32() / FADE.as_secs_f32();
        (1. - progress * progress * (3. - 2. * progress), true)
    }
}

impl ScrollWidget {
    pub(crate) fn update_bar_hover(
        &mut self,
        bounds: Rect,
        pointer: Option<Point>,
        now: Duration,
    ) -> bool {
        if !self.bars.timed || !self.scrollable() || self.style.disabled {
            return false;
        }
        let inside = pointer.is_some_and(|point| bounds.contains(point));
        let track =
            pointer.and_then(|point| self.scrollbar_at(bounds, point).map(|(axis, _)| axis));
        if self.bars.inside == inside && self.bars.track == track {
            return false;
        }
        self.bars.inside = inside;
        // Leaving the viewport isn't scroll activity. Only a pinned track
        // needs a new hold deadline when the pointer leaves it.
        if !inside && track.is_none() && self.bars.track.is_none() {
            return false;
        }
        self.bars.track = track;
        self.bars.reveal(now);
        true
    }

    pub(super) fn bars_accept_press(&self) -> bool {
        !self.bars.timed || self.bars.shown.get()
    }
}
