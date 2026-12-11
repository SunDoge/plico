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
        Self(-(duration.as_nanos().min(i128::MAX as u128) as i128))
    }
}

impl From<Duration> for TimelineOffset {
    fn from(value: Duration) -> Self {
        Self::after(value)
    }
}

/// Where a tween or label begins on a [`Timeline`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    kind: PlacementKind,
    offset: TimelineOffset,
    label: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlacementKind {
    AfterPrevious,
    WithPrevious,
    AtTime,
    AtLabel,
}

pub fn after_previous(offset: impl Into<TimelineOffset>) -> Placement {
    Placement {
        kind: PlacementKind::AfterPrevious,
        offset: offset.into(),
        label: None,
    }
}

pub fn with_previous(offset: impl Into<TimelineOffset>) -> Placement {
    Placement {
        kind: PlacementKind::WithPrevious,
        offset: offset.into(),
        label: None,
    }
}

pub fn at_time(time: Duration) -> Placement {
    Placement {
        kind: PlacementKind::AtTime,
        offset: time.into(),
        label: None,
    }
}

pub fn at_label(label: &'static str, offset: impl Into<TimelineOffset>) -> Placement {
    Placement {
        kind: PlacementKind::AtLabel,
        offset: offset.into(),
        label: Some(label),
    }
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

/// Playback controls for a [`Timeline`].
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

#[derive(Clone, Copy)]
struct Segment {
    start: Duration,
    duration: Duration,
    from: f32,
    to: f32,
    ease: Easing,
}

#[derive(Default)]
struct TimelineState {
    declared_epoch: u64,
    started: bool,
    built: bool,
    moving: bool,
    reverse: bool,
    holding: bool,
    run: u64,
    raw: Duration,
    duration: Duration,
    build: Duration,
    time: Duration,
    last_now: Duration,
    done: bool,
    over: bool,
    at_start: bool,
    rested_epoch: u64,
}

/// Standalone playhead state for retained-tree timelines.
#[derive(Default)]
pub struct TimelinePlayhead {
    state: TimelineState,
    epoch: u64,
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
        self.epoch = self.epoch.wrapping_add(1);
        let epoch = self.epoch;
        self.state.declared_epoch = epoch;
        self.state.duration = options.duration.unwrap_or(self.state.build);
        self.state.build = Duration::ZERO;
        let mut request_frame = false;
        tick(
            &mut self.state,
            options,
            now,
            reduced_motion,
            epoch,
            &mut request_frame,
        );
        TimelinePass {
            state: &mut self.state,
            epoch,
            request_frame,
            fixed_duration: options.duration.is_some(),
            previous_start: Duration::ZERO,
            previous_end: Duration::ZERO,
            labels: Vec::new(),
        }
    }
}

/// One frame's timeline pass backed by [`TimelinePlayhead`].
pub struct TimelinePass<'a> {
    state: &'a mut TimelineState,
    epoch: u64,
    request_frame: bool,
    fixed_duration: bool,
    previous_start: Duration,
    previous_end: Duration,
    labels: Vec<(&'static str, Duration)>,
}

impl TimelinePass<'_> {
    pub fn tween(&mut self, tween: Tween) -> f32 {
        self.sample(tween, None)
    }

    pub fn tween_at(&mut self, tween: Tween, placement: Placement) -> f32 {
        self.sample(tween, Some(placement))
    }

    fn sample(&mut self, tween: Tween, placement: Option<Placement>) -> f32 {
        assert!(
            tween.from.is_finite() && tween.to.is_finite(),
            "timeline tween endpoints must be finite"
        );
        let start = self.place(placement);
        let segment = Segment {
            start,
            duration: tween.duration,
            from: tween.from,
            to: tween.to,
            ease: tween.ease,
        };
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
                self.request_frame = true;
            }
        }
        let value = show(self.state, segment, self.fixed_duration);
        self.previous_start = start;
        self.previous_end = end;
        value
    }

    pub fn label(&mut self, name: &'static str) {
        self.mark_label(name, None);
    }

    pub fn label_at(&mut self, name: &'static str, placement: Placement) {
        self.mark_label(name, Some(placement));
    }

    fn mark_label(&mut self, name: &'static str, placement: Option<Placement>) {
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
        self.state.rested_epoch == self.epoch
    }

    pub fn needs_animation_frame(&self) -> bool {
        self.request_frame
    }

    fn place(&self, placement: Option<Placement>) -> Duration {
        let placement = placement.unwrap_or_else(|| after_previous(Duration::ZERO));
        let base = match placement.kind {
            PlacementKind::AfterPrevious => self.previous_end,
            PlacementKind::WithPrevious => self.previous_start,
            PlacementKind::AtTime => Duration::ZERO,
            PlacementKind::AtLabel => {
                let label = placement.label.expect("label placement has a label");
                self.labels
                    .iter()
                    .rev()
                    .find_map(|(name, at)| (*name == label).then_some(*at))
                    .unwrap_or_else(|| panic!("timeline has no label {label}"))
            }
        };
        add_offset(base, placement.offset)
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

fn show(state: &TimelineState, segment: Segment, fixed_duration: bool) -> f32 {
    if state.over && (!fixed_duration || state.at_start) {
        return if state.at_start {
            segment.from
        } else {
            segment.to
        };
    }
    if segment.duration.is_zero() {
        return if state.time >= segment.start {
            segment.to
        } else {
            segment.from
        };
    }
    if state.time <= segment.start {
        return segment.from;
    }
    let end = segment.start.saturating_add(segment.duration);
    if state.time >= end {
        return segment.to;
    }
    let progress = (state.time - segment.start).as_secs_f64() / segment.duration.as_secs_f64();
    let eased = segment.ease.sample(progress) as f32;
    segment.from + (segment.to - segment.from) * eased
}

fn tick(
    state: &mut TimelineState,
    options: TimelineOptions,
    now: Duration,
    reduced_motion: bool,
    epoch: u64,
    request_frame: &mut bool,
) {
    if !state.started {
        state.started = true;
        state.last_now = now;
        state.run = options.run;
        if options.reverse && options.duration.is_some() {
            state.raw = options
                .delay
                .saturating_add(total_duration(state.duration, options).unwrap_or(state.duration));
        }
        cue(state, options, reduced_motion, epoch, request_frame);
        return;
    }
    state.built = true;
    let delta = now.saturating_sub(state.last_now);
    state.last_now = now;
    if !delta.is_zero() && state.moving {
        if state.reverse {
            state.raw = state
                .raw
                .saturating_sub(delta)
                .max(options.delay.min(state.raw));
        } else {
            state.raw = state.raw.saturating_add(delta);
        }
    }
    cue(state, options, reduced_motion, epoch, request_frame);
}

fn cue(
    state: &mut TimelineState,
    options: TimelineOptions,
    reduced_motion: bool,
    epoch: u64,
    request_frame: &mut bool,
) {
    if state.run != options.run {
        state.run = options.run;
        state.raw = Duration::ZERO;
        state.done = false;
        state.over = false;
        state.rested_epoch = 0;
        if options.reverse {
            state.raw = options
                .delay
                .saturating_add(total_duration(state.duration, options).unwrap_or(state.duration));
        }
    }
    state.reverse = options.reverse;
    let held = if let Some(seek) = options.seek {
        state.raw = options.delay.saturating_add(seek);
        true
    } else if let Some(progress) = options.progress {
        state.raw = options
            .delay
            .saturating_add(state.duration.mul_f32(progress.clamp(0., 1.)));
        true
    } else {
        false
    };
    if held {
        state.over = false;
    } else if !options.paused && !options.non_motion && reduced_motion {
        state.over = true;
    }
    if state.over {
        state.at_start =
            options.reverse || options.alternate && (options.repeat.saturating_add(1)) % 2 == 0;
        state.time = if state.at_start {
            Duration::ZERO
        } else {
            state.duration
        };
        state.done = true;
        state.moving = false;
        state.holding = true;
        if state.rested_epoch == 0 {
            state.rested_epoch = epoch;
        }
        return;
    }
    if let Some(end) = total_duration(state.duration, options) {
        state.raw = state.raw.min(options.delay.saturating_add(end));
    }
    let raw = state.raw.saturating_sub(options.delay);
    let (time, _, done) = playhead(
        raw,
        state.duration,
        options.repeat,
        options.alternate,
        options.repeat_delay,
    );
    state.time = time;
    state.done = if options.reverse { raw.is_zero() } else { done };
    if !raw.is_zero() && state.duration.is_zero() {
        state.done = state.built;
    }
    state.holding = options.paused || held;
    state.moving = !state.done && !state.holding;
    if state.done {
        if state.rested_epoch == 0 {
            state.rested_epoch = epoch;
        }
        return;
    }
    state.rested_epoch = 0;
    if state.moving || held && !state.built && options.duration.is_none() {
        *request_frame = true;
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
