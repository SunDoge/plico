//! Shared paint-clock presence for retained overlays.

use std::time::Duration;

use plico::{Animation, Easing, Motion, ValueChannel};

use crate::PaintCx;

pub(super) struct Presence {
    channel: ValueChannel,
    pub(super) motion: Motion,
    pub(super) exit_at: Option<Duration>,
}

impl Presence {
    pub(super) fn new(now: Duration, open: bool, motion: Motion) -> Self {
        let mut presence = Self {
            channel: ValueChannel::new(0., now),
            motion,
            exit_at: None,
        };
        if open {
            presence.set_open(now, true, motion);
        }
        presence
    }

    pub(super) fn set_open(&mut self, now: Duration, open: bool, motion: Motion) {
        self.motion = motion;
        self.exit_at = (!open && motion != Motion::None)
            .then(|| now.saturating_add(Duration::from_millis(u64::from(motion.duration_ms()))));
        self.channel.sample(
            now,
            f32::from(open),
            self.settings(),
            motion == Motion::None,
        );
    }

    fn settings(&self) -> Animation {
        Animation::tween(
            Duration::from_millis(u64::from(self.motion.duration_ms())),
            Easing::EaseOut,
        )
    }

    pub(super) fn sample(&self, cx: &mut PaintCx<'_>, open: bool) -> f32 {
        let mut channel = self.channel;
        let (opacity, moving) = channel.sample(
            cx.now(),
            f32::from(open),
            self.settings(),
            cx.display_preferences().reduce_motion,
        );
        if moving {
            cx.repaint_next_frame();
        }
        opacity
    }
}
