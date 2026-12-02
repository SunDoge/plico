//! Scalar keyframe playback following MyGO ui/motion.go at 2b2ff53d (MIT).
use super::{REPEAT_FOREVER, playhead};
use crate::{Easing, UiContext};
use std::{cell::RefCell, time::Duration};

/// A timed value. The easing belongs to the segment arriving at this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyframe {
    pub at: Duration,
    pub value: f32,
    pub ease: Easing,
}

impl Keyframe {
    pub const fn new(at: Duration, value: f32) -> Self {
        Self {
            at,
            value,
            ease: Easing::Linear,
        }
    }
    pub const fn easing(mut self, ease: Easing) -> Self {
        self.ease = ease;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyframeOptions {
    /// Change to replay, starting at the old sequence's current value.
    pub run: u64,
    /// Additional plays, or REPEAT_FOREVER.
    pub repeat: i32,
    pub alternate: bool,
    pub delay: Duration,
    pub repeat_delay: Duration,
    pub non_motion: bool,
}

struct Sequence {
    start: Duration,
    from: f32,
    options: KeyframeOptions,
    frames: Box<[Keyframe]>,
    done: Option<f32>,
}

impl Sequence {
    fn new(now: Duration, from: f32, frames: &[Keyframe], options: KeyframeOptions) -> Self {
        Self {
            start: now.saturating_add(options.delay),
            from,
            options,
            frames: frames.into(),
            done: None,
        }
    }

    fn sample(&self, now: Duration, finish_now: bool) -> (f32, bool) {
        if let Some(value) = self.done {
            return (value, true);
        }
        let options = self.options;
        let last = self.frames.last().unwrap();
        let (at, iteration, done) = playhead(
            now.saturating_sub(self.start),
            last.at,
            options.repeat,
            options.alternate,
            options.repeat_delay,
        );
        if done || finish_now {
            let back_at_start = options.alternate && options.repeat % 2 != 0;
            return (
                if back_at_start {
                    self.frames[0].value
                } else {
                    last.value
                },
                true,
            );
        }
        let index = self.frames[1..].partition_point(|frame| frame.at < at);
        let (a, b) = (self.frames[index], self.frames[index + 1]);
        let from = if index == 0 && iteration == 0 {
            self.from
        } else {
            a.value
        };
        let t = (at - a.at).as_secs_f64() / (b.at - a.at).as_secs_f64();
        let ease = b.ease.sample(t);
        (
            (f64::from(from) + (f64::from(b.value) - f64::from(from)) * ease) as f32,
            false,
        )
    }
}

impl UiContext<'_> {
    /// Play a retained sequence on the frame clock. Frames are captured when
    /// the run begins. Change `options.run` to replace them without a jump.
    pub fn keyframes(
        &mut self,
        key: &'static str,
        frames: &[Keyframe],
        options: KeyframeOptions,
    ) -> f32 {
        assert!(
            frames.len() >= 2 && frames[0].at.is_zero(),
            "keyframes must start at zero and include an endpoint"
        );
        assert!(
            frames.iter().all(|frame| frame.value.is_finite())
                && frames.windows(2).all(|w| w[0].at < w[1].at),
            "keyframes need finite values and strictly increasing times"
        );
        assert!(
            options.repeat >= REPEAT_FOREVER,
            "invalid keyframe repeat count"
        );
        let now = self.now();
        let reduced = self.display_preferences().reduce_motion;
        let state = self.channel_state(6, key, || {
            RefCell::new(Sequence::new(now, frames[0].value, frames, options))
        });
        let state = state.read();
        let mut seq = state.borrow_mut();
        if seq.options.run != options.run {
            let (from, _) = seq.sample(now, false);
            *seq = Sequence::new(now, from, frames, options);
        }
        let (value, done) = seq.sample(now, reduced && !options.non_motion);
        if done {
            seq.done = Some(value);
        } else if now < seq.start {
            self.request_rebuild_at(seq.start);
        } else {
            self.request_animation_frame();
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_delay_and_alternating_repeat_use_the_correct_endpoints() {
        let ms = Duration::from_millis;
        let frames = [Keyframe::new(ms(0), 2.), Keyframe::new(ms(100), 12.)];
        let options = KeyframeOptions {
            delay: ms(20),
            repeat: 1,
            repeat_delay: ms(30),
            alternate: true,
            ..Default::default()
        };
        let sequence = Sequence::new(ms(0), 7., &frames, options);
        for (time, value, done) in [
            (10, 7., false),
            (20, 7., false),
            (70, 9.5, false),
            (120, 12., false),
            (145, 12., false),
            (200, 7., false),
            (250, 2., true),
        ] {
            assert_eq!(sequence.sample(ms(time), false), (value, done));
        }
        assert_eq!(sequence.sample(ms(10), true), (2., true));
        let sequence = Sequence::new(
            ms(0),
            7.,
            &frames,
            KeyframeOptions {
                alternate: false,
                ..options
            },
        );
        assert_eq!(sequence.sample(ms(150), false), (2., false));
        assert_eq!(sequence.sample(ms(200), true), (12., true));
    }
}
