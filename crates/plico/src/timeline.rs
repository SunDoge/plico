//! Coordinated scalar tweens on a shared playhead.
//!
//! Adapted from MyGO `ui/timeline.go` at revision
//! `f651b1061d917336f31c3ede523cb49c524172eb` (MIT). See
//! `licenses/MyGo-MIT.txt`.
mod keyframes;
pub use keyframes::{Keyframe, KeyframeOptions, KeyframePlayback};

use crate::Easing;
use std::time::Duration;

/// A sampled phase in a repeating, discrete timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopPhase {
    /// Zero-based phase index in the supplied duration list.
    pub index: usize,
    /// Zero-based repetition of the entire list.
    pub cycle: u64,
}

/// A timed pulse sampled on the injected frame clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pulse {
    pub active: bool,
    /// True once when the hold expires. Cancelling does not report completion.
    pub finished: bool,
}

/// Repeat a timeline for as long as it remains declared.
pub const REPEAT_FOREVER: i32 = -1;

/// A signed offset used by relative timeline placements.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimelineOffset(i128);

impl TimelineOffset {
    pub fn after(duration: Duration) -> Self {
        Self(duration.as_nanos().min(i128::MAX as u128) as i128)
    }

    /// A negative offset, used to overlap adjacent tweens.
    pub fn before(duration: Duration) -> Self {
        Self(-Self::after(duration).0)
    }
}

impl From<Duration> for TimelineOffset {
    fn from(value: Duration) -> Self {
        Self::after(value)
    }
}

/// Where a tween or label begins in a [timeline pass](TimelinePass).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement(Anchor, TimelineOffset);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Anchor {
    PreviousEnd,
    PreviousStart,
    Origin,
    Label(&'static str),
}

pub fn after_previous(offset: impl Into<TimelineOffset>) -> Placement {
    Placement(Anchor::PreviousEnd, offset.into())
}

pub fn with_previous(offset: impl Into<TimelineOffset>) -> Placement {
    Placement(Anchor::PreviousStart, offset.into())
}

pub fn at_time(time: Duration) -> Placement {
    Placement(Anchor::Origin, time.into())
}

pub fn at_label(label: &'static str, offset: impl Into<TimelineOffset>) -> Placement {
    Placement(Anchor::Label(label), offset.into())
}

/// One scalar value moving between two endpoints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub duration: Duration,
    pub ease: Easing,
}

impl Tween {
    pub const fn new(from: f32, to: f32, duration: Duration) -> Self {
        Self {
            from,
            to,
            duration,
            ease: Easing::EaseOut,
        }
    }

    pub const fn easing(mut self, ease: Easing) -> Self {
        self.ease = ease;
        self
    }
}

/// Playback controls for a [timeline](TimelinePlayhead).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimelineOptions {
    /// Changing this value restarts playback.
    pub run: u64,
    /// A known clip length. It makes a seek, fractional progress or reversed
    /// start exact on the first frame. When omitted, the last declaration
    /// determines the duration, as in MyGO's dynamically built timelines.
    pub duration: Option<Duration>,
    /// Additional plays after the first, or [`REPEAT_FOREVER`].
    pub repeat: i32,
    pub alternate: bool,
    pub delay: Duration,
    pub repeat_delay: Duration,
    pub paused: bool,
    pub reverse: bool,
    pub seek: Option<Duration>,
    pub progress: Option<f32>,
    /// Continue opacity, blur and other non-spatial motion under reduced motion.
    pub non_motion: bool,
}

/// Standalone playhead state for retained-tree timelines.
#[derive(Default)]
pub struct TimelinePlayhead {
    moving: bool,
    reverse: bool,
    holding: bool,
    run: u64,
    raw: Duration,
    duration: Duration,
    build: Duration,
    time: Duration,
    last_now: Option<Duration>,
    done: bool,
    over: bool,
    at_start: bool,
}

impl TimelinePlayhead {
    pub fn begin(
        &mut self,
        options: TimelineOptions,
        now: Duration,
        reduced_motion: bool,
    ) -> TimelinePass<'_> {
        assert!(
            options.repeat >= REPEAT_FOREVER,
            "a timeline repeat must be REPEAT_FOREVER or nonnegative"
        );
        if let Some(progress) = options.progress {
            assert!(progress.is_finite(), "timeline progress must be finite");
        }
        assert!(
            options.seek.is_none() || options.progress.is_none(),
            "a timeline takes seek or progress, not both"
        );
        self.duration = options.duration.unwrap_or(self.build);
        self.build = Duration::ZERO;
        let was_done = self.done && self.run == options.run;
        let first = self.last_now.is_none();
        self.tick(options, now);
        let seeking = self.cue(options, first, reduced_motion);
        let fixed_duration = options.duration.is_some();
        // A seek with an implicit length needs the duration learned in the first pass.
        let needs_duration = first && seeking && !self.done && !fixed_duration;
        let arrived = self.done && !was_done;
        TimelinePass::with_defaults(self, arrived, needs_duration, fixed_duration)
    }

    // Advance according to the previous frame's direction before applying
    // this frame's new seek, pause or reversal.
    fn tick(&mut self, options: TimelineOptions, now: Duration) {
        let previous = self.last_now.replace(now);
        if let Some(previous) = previous
            && self.run == options.run
        {
            if self.moving {
                let delta = now.saturating_sub(previous);
                self.raw = if self.reverse {
                    self.raw
                        .saturating_sub(delta)
                        .max(options.delay.min(self.raw))
                } else {
                    self.raw.saturating_add(delta)
                };
            }
            return;
        }

        self.run = options.run;
        self.over = false;
        self.raw = if options.reverse && (previous.is_some() || options.duration.is_some()) {
            options
                .delay
                .saturating_add(total_duration(self.duration, options).unwrap_or(self.duration))
        } else {
            Duration::ZERO
        };
    }

    fn cue(&mut self, options: TimelineOptions, first: bool, reduced_motion: bool) -> bool {
        self.reverse = options.reverse;
        let seek = options.seek.or_else(|| {
            options
                .progress
                .map(|p| self.duration.mul_f32(p.clamp(0., 1.)))
        });
        if let Some(at) = seek {
            self.raw = options.delay.saturating_add(at);
            self.over = false;
        } else if !options.paused && !options.non_motion && reduced_motion {
            self.over = true;
        }
        if self.over {
            self.at_start =
                options.reverse || options.alternate && (options.repeat.saturating_add(1)) % 2 == 0;
            self.time = if self.at_start {
                Duration::ZERO
            } else {
                self.duration
            };
            self.done = true;
        } else {
            if let Some(end) = total_duration(self.duration, options) {
                self.raw = self.raw.min(options.delay.saturating_add(end));
            }
            let raw = self.raw.saturating_sub(options.delay);
            let (time, _, done) = playhead(
                raw,
                self.duration,
                options.repeat,
                options.alternate,
                options.repeat_delay,
            );
            self.time = time;
            self.done = if !raw.is_zero() && self.duration.is_zero() {
                !first
            } else if options.reverse {
                raw.is_zero()
            } else {
                done
            };
        }
        self.holding = self.over || options.paused || seek.is_some();
        self.moving = !self.done && !self.holding;
        seek.is_some()
    }
}

/// One frame's timeline pass backed by [`TimelinePlayhead`].
#[derive(crate::Defaults)]
#[required(state, arrived, needs_duration, fixed_duration)]
pub struct TimelinePass<'a> {
    state: &'a mut TimelinePlayhead,
    arrived: bool,
    needs_duration: bool,
    fixed_duration: bool,
    previous_start: Duration,
    previous_end: Duration,
    labels: Vec<(&'static str, Duration)>,
}

impl TimelinePass<'_> {
    pub fn tween(&mut self, tween: Tween) -> f32 {
        self.tween_at(tween, after_previous(Duration::ZERO))
    }

    pub fn tween_at(&mut self, tween: Tween, placement: Placement) -> f32 {
        assert!(
            tween.from.is_finite() && tween.to.is_finite(),
            "timeline tween endpoints must be finite"
        );
        let start = self.place(placement);
        let end = start.saturating_add(tween.duration);
        if end > self.state.build {
            self.state.build = end;
            if !self.fixed_duration
                && self.state.done
                && !self.state.over
                && !self.state.reverse
                && !self.state.holding
                && end > self.state.duration
            {
                self.state.moving = true;
            }
        }
        self.previous_start = start;
        self.previous_end = end;
        if self.state.over && (!self.fixed_duration || self.state.at_start) {
            return if self.state.at_start {
                tween.from
            } else {
                tween.to
            };
        }
        let at = self.state.time;
        if at < start || (at == start && !tween.duration.is_zero()) {
            return tween.from;
        }
        if at >= end {
            return tween.to;
        }
        let progress = (at - start).as_secs_f64() / tween.duration.as_secs_f64();
        tween.from + (tween.to - tween.from) * tween.ease.sample(progress) as f32
    }

    pub fn label(&mut self, name: &'static str) {
        self.label_at(name, after_previous(Duration::ZERO));
    }

    pub fn label_at(&mut self, name: &'static str, placement: Placement) {
        let at = self.place(placement);
        self.labels.push((name, at));
    }

    pub fn duration(&self) -> Duration {
        if self.fixed_duration {
            self.state.duration
        } else {
            self.state.build.max(self.state.duration)
        }
    }

    pub fn time(&self) -> Duration {
        if self.state.over {
            return if self.state.at_start {
                Duration::ZERO
            } else {
                self.duration()
            };
        }
        self.state.time.min(self.duration())
    }

    pub fn progress(&self) -> f32 {
        let duration = self.duration();
        if duration.is_zero() {
            return 0.;
        }
        (self.time().as_secs_f64() / duration.as_secs_f64()).clamp(0., 1.) as f32
    }

    pub fn settled(&self) -> bool {
        self.state.done
            && (self.fixed_duration
                || self.state.over
                || self.state.reverse
                || self.state.build <= self.state.duration)
    }

    pub fn arrived(&self) -> bool {
        self.arrived
    }

    pub fn needs_animation_frame(&self) -> bool {
        self.state.moving || self.needs_duration
    }

    fn place(&self, Placement(anchor, offset): Placement) -> Duration {
        let base = match anchor {
            Anchor::PreviousEnd => self.previous_end,
            Anchor::PreviousStart => self.previous_start,
            Anchor::Origin => Duration::ZERO,
            Anchor::Label(label) => self
                .labels
                .iter()
                .rev()
                .find_map(|(name, at)| (*name == label).then_some(*at))
                .unwrap_or_else(|| panic!("timeline has no label {label}")),
        };
        add_offset(base, offset)
    }
}

fn add_offset(base: Duration, offset: TimelineOffset) -> Duration {
    let magnitude = Duration::from_nanos(offset.0.unsigned_abs().min(u64::MAX as u128) as u64);
    if offset.0 < 0 {
        base.saturating_sub(magnitude)
    } else {
        base.saturating_add(magnitude)
    }
}

fn total_duration(duration: Duration, options: TimelineOptions) -> Option<Duration> {
    if options.repeat == REPEAT_FOREVER || duration.is_zero() {
        return None;
    }
    let plays = options.repeat as u32 + 1;
    Some(
        duration
            .saturating_mul(plays)
            .saturating_add(options.repeat_delay.saturating_mul(plays - 1)),
    )
}

fn playhead(
    raw: Duration,
    duration: Duration,
    repeat: i32,
    alternate: bool,
    repeat_delay: Duration,
) -> (Duration, u128, bool) {
    if raw.is_zero() || duration.is_zero() {
        return (raw, 0, false);
    }
    let period = duration.saturating_add(repeat_delay).max(duration);
    let period_nanos = period.as_nanos();
    let iteration = raw.as_nanos() / period_nanos;
    let rest_nanos = raw.as_nanos() % period_nanos;
    let plays = repeat as i128 + 1;
    if repeat != REPEAT_FOREVER
        && (iteration as i128 >= plays
            || iteration as i128 == plays - 1 && rest_nanos >= duration.as_nanos())
    {
        return (
            if alternate && plays % 2 == 0 {
                Duration::ZERO
            } else {
                duration
            },
            iteration,
            true,
        );
    }
    let rest = rest_nanos.min(duration.as_nanos());
    let mut at = Duration::new((rest / 1_000_000_000) as u64, (rest % 1_000_000_000) as u32);
    if alternate && iteration % 2 == 1 {
        at = duration.saturating_sub(at);
    }
    (at, iteration, false)
}

#[cfg(test)]
mod fixed_duration_tests {
    use super::*;

    const CLIP: Duration = Duration::from_millis(400);
    const TRACK: Tween = Tween::new(0., 1., CLIP).easing(Easing::Linear);

    #[test]
    fn fractional_seek_uses_the_clip_extent_on_the_first_frame() {
        let mut playhead = TimelinePlayhead::default();
        let mut pass = playhead.begin(
            TimelineOptions {
                duration: Some(CLIP),
                progress: Some(0.5),
                ..Default::default()
            },
            Duration::ZERO,
            false,
        );
        assert_eq!(pass.tween(TRACK), 0.5);
        assert_eq!(pass.time(), CLIP / 2);
        assert!(!pass.needs_animation_frame());
    }

    #[test]
    fn reverse_from_a_held_time_preserves_the_pose_and_stops_at_zero() {
        let mut playhead = TimelinePlayhead::default();
        let reversed = TimelineOptions {
            duration: Some(CLIP),
            reverse: true,
            ..Default::default()
        };
        let held = TimelineOptions {
            seek: Some(CLIP / 2),
            ..reversed
        };
        assert_eq!(
            playhead.begin(held, Duration::ZERO, false).tween(TRACK),
            0.5
        );
        let resume = Duration::from_secs(1);
        assert_eq!(playhead.begin(reversed, resume, false).tween(TRACK), 0.5);
        assert_eq!(
            playhead
                .begin(reversed, resume + CLIP / 4, false)
                .tween(TRACK),
            0.25
        );
        let mut end = playhead.begin(reversed, resume + CLIP / 2, false);
        assert_eq!(end.tween(TRACK), 0.);
        assert!(end.settled());
        assert!(!end.needs_animation_frame());
    }

    #[test]
    fn relative_placement_uses_the_last_segment_and_the_latest_matching_label() {
        let mut head = TimelinePlayhead::default();
        let options = TimelineOptions {
            duration: Some(CLIP),
            seek: Some(CLIP / 2),
            ..Default::default()
        };
        let mut pass = head.begin(options, Duration::ZERO, false);
        assert_eq!(pass.tween_at(TRACK, at_time(CLIP / 4)), 0.25);
        assert_eq!(
            pass.tween_at(TRACK, with_previous(TimelineOffset::before(CLIP))),
            0.5
        );
        pass.label("cut");
        assert_eq!(
            pass.tween_at(TRACK, at_label("cut", TimelineOffset::before(CLIP * 3 / 4))),
            0.25
        );
        pass.label_at("cut", at_time(CLIP / 2));
        let step = Tween::new(0., 1., Duration::ZERO);
        assert_eq!(pass.tween_at(step, at_label("cut", Duration::ZERO)), 1.);
        assert_eq!(pass.tween_at(step, after_previous(CLIP)), 0.);
    }

    #[test]
    fn a_held_seek_learns_the_clip_length_then_announces_each_finish_once() {
        let mut head = TimelinePlayhead::default();
        let mut options = TimelineOptions {
            progress: Some(1.),
            ..Default::default()
        };
        let mut first = head.begin(options, Duration::ZERO, false);
        assert_eq!(first.tween(TRACK), 0.);
        assert!(first.needs_animation_frame());
        for (run, arrived) in [(0, true), (0, false), (1, true), (1, false)] {
            options.run = run;
            let mut pass = head.begin(options, CLIP, false);
            assert_eq!(pass.tween(TRACK), 1.);
            assert_eq!(pass.arrived(), arrived);
            assert!(pass.settled());
            assert!(!pass.needs_animation_frame());
        }
    }

    #[test]
    fn a_fixed_clip_can_start_backwards_without_a_warmup_frame() {
        let mut playhead = TimelinePlayhead::default();
        let mut end = playhead.begin(
            TimelineOptions {
                duration: Some(CLIP),
                reverse: true,
                ..Default::default()
            },
            Duration::ZERO,
            false,
        );
        assert_eq!(end.tween(TRACK), 1.);
        assert!(end.needs_animation_frame());
    }
}
