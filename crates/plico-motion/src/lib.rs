//! Renderer-owned animation primitives.
//!
//! Motions are sampled from elapsed time supplied by the host. They start no
//! threads, retain no JavaScript callbacks, and can therefore run while the
//! application runtime is otherwise idle.

use std::{collections::HashMap, hash::Hash, time::Duration};

use serde::Deserialize;
use slotmap::{SlotMap, new_key_type};

/// Opaque identifier for a runtime-owned scalar animation curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ValueMotionId(u32);

impl ValueMotionId {
    /// Recreate an identifier received across the private host protocol.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Numeric representation used by the private host protocol.
    pub const fn into_raw(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
enum ValueMotionDescriptor {
    Tween {
        duration: f64,
        #[serde(default)]
        easing: ValueEasing,
    },
    Spring {
        #[serde(default = "default_value_stiffness")]
        stiffness: f64,
        #[serde(default = "default_value_damping")]
        damping: f64,
        #[serde(default = "default_value_mass")]
        mass: f64,
        #[serde(default)]
        velocity: f64,
        #[serde(default = "default_epsilon")]
        rest_delta: f64,
        #[serde(default = "default_rest_speed")]
        rest_speed: f64,
    },
}

fn default_value_stiffness() -> f64 {
    170.0
}
fn default_value_damping() -> f64 {
    26.0
}
fn default_value_mass() -> f64 {
    1.0
}
fn default_rest_speed() -> f64 {
    0.01
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ValueEasing {
    Linear,
    EaseIn,
    #[default]
    EaseOut,
    EaseInOut,
    CircIn,
    CircOut,
    CircInOut,
    BackIn,
    BackOut,
    BackInOut,
    Anticipate,
    CubicBezier(#[serde(deserialize_with = "deserialize_bezier")] plico::CubicBezier),
}

impl ValueEasing {
    fn sample(self, value: f64) -> f64 {
        let value = value.clamp(0.0, 1.0);
        match self {
            Self::Linear => value,
            Self::EaseIn => value.powi(3),
            Self::EaseOut => 1.0 - (1.0 - value).powi(3),
            Self::EaseInOut if value < 0.5 => 4.0 * value.powi(3),
            Self::EaseInOut => 1.0 - (-2.0 * value + 2.0).powi(3) / 2.0,
            Self::CircIn => 1.0 - (1.0 - value * value).sqrt(),
            Self::CircOut => (1.0 - (value - 1.0).powi(2)).sqrt(),
            Self::CircInOut if value < 0.5 => (1.0 - (1.0 - (2.0 * value).powi(2)).sqrt()) / 2.0,
            Self::CircInOut => ((1.0 - (-2.0 * value + 2.0).powi(2)).sqrt() + 1.0) / 2.0,
            Self::BackIn => back_in(value),
            Self::BackOut => 1.0 - back_in(1.0 - value),
            Self::BackInOut if value < 0.5 => back_in(value * 2.0) / 2.0,
            Self::BackInOut => (2.0 - back_in((1.0 - value) * 2.0)) / 2.0,
            Self::Anticipate if value < 0.5 => back_in(value * 2.0) / 2.0,
            Self::Anticipate => (1.0 + (1.0 - (1.0 - value) * 2.0).powi(2)) / 2.0,
            Self::CubicBezier(curve) => plico::Easing::CubicBezier(curve).sample(value),
        }
    }
}

fn back_in(value: f64) -> f64 {
    const OVERSHOOT: f64 = 1.70158;
    (OVERSHOOT + 1.0) * value.powi(3) - OVERSHOOT * value.powi(2)
}

fn deserialize_bezier<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<plico::CubicBezier, D::Error> {
    <[f32; 4]>::deserialize(input)?
        .try_into()
        .map_err(serde::de::Error::custom)
}

/// One normalized scalar sample produced by the Rust animation engine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueMotionSample {
    /// Normalized value. Springs may temporarily overshoot `0..=1`.
    pub value: f64,
    /// Instantaneous normalized velocity per second.
    pub velocity: f64,
    /// Whether the finite curve has reached its exact endpoint.
    pub done: bool,
}

/// Runtime-owned registry for scalar curves used by JavaScript motion values.
#[derive(Default)]
pub struct ValueMotionStore {
    next: u32,
    motions: HashMap<ValueMotionId, ValueMotionDescriptor>,
}

impl ValueMotionStore {
    /// Parse and retain a curve descriptor.
    pub fn create_json(&mut self, json: &str) -> Result<ValueMotionId, String> {
        let descriptor: ValueMotionDescriptor =
            serde_json::from_str(json).map_err(|error| error.to_string())?;
        validate_value_motion(descriptor)?;
        self.next = self.next.wrapping_add(1).max(1);
        let id = ValueMotionId(self.next);
        self.motions.insert(id, descriptor);
        Ok(id)
    }

    /// Sample a retained curve at elapsed seconds.
    pub fn sample(&self, id: ValueMotionId, elapsed: f64) -> Option<ValueMotionSample> {
        let descriptor = *self.motions.get(&id)?;
        let elapsed = elapsed.max(0.0);
        Some(match descriptor {
            ValueMotionDescriptor::Tween { duration, easing } => {
                let progress = if duration == 0.0 {
                    1.0
                } else {
                    (elapsed / duration).clamp(0.0, 1.0)
                };
                ValueMotionSample {
                    value: easing.sample(progress),
                    velocity: 0.0,
                    done: progress >= 1.0,
                }
            }
            ValueMotionDescriptor::Spring {
                stiffness,
                damping,
                mass,
                velocity,
                rest_delta,
                rest_speed,
            } => {
                let options = SpringPhysics {
                    mass,
                    stiffness,
                    damping,
                    precision: rest_delta,
                };
                let (displacement, velocity) = options.sample(-1.0, velocity, elapsed);
                let done = displacement.abs() <= rest_delta && velocity.abs() <= rest_speed;
                ValueMotionSample {
                    value: if done { 1.0 } else { 1.0 + displacement },
                    velocity: if done { 0.0 } else { velocity },
                    done,
                }
            }
        })
    }

    /// Remove a retained curve and invalidate its handle.
    pub fn remove(&mut self, id: ValueMotionId) -> bool {
        self.motions.remove(&id).is_some()
    }
}

fn validate_value_motion(descriptor: ValueMotionDescriptor) -> Result<(), String> {
    match descriptor {
        ValueMotionDescriptor::Tween { duration, .. }
            if !duration.is_finite() || duration < 0.0 =>
        {
            Err("motion duration must be finite and non-negative".into())
        }
        ValueMotionDescriptor::Spring {
            stiffness,
            damping,
            mass,
            velocity,
            rest_delta,
            rest_speed,
        } if !stiffness.is_finite()
            || stiffness <= 0.0
            || !damping.is_finite()
            || damping < 0.0
            || !mass.is_finite()
            || mass <= 0.0
            || !velocity.is_finite()
            || !rest_delta.is_finite()
            || rest_delta <= 0.0
            || !rest_speed.is_finite()
            || rest_speed <= 0.0 =>
        {
            Err("invalid spring parameters".into())
        }
        _ => Ok(()),
    }
}

new_key_type! {
    /// Generational identity for one renderer-owned motion.
    pub struct MotionId;
}

pub use plico::{Easing, SpringPhysics};

fn sanitize_spring(physics: SpringPhysics) -> SpringPhysics {
    let defaults = SpringPhysics::default();
    SpringPhysics {
        mass: positive_or(physics.mass, defaults.mass),
        stiffness: positive_or(physics.stiffness, defaults.stiffness),
        damping: non_negative_or(physics.damping, defaults.damping),
        precision: positive_or(physics.precision, defaults.precision),
    }
}

fn positive_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

fn non_negative_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        fallback
    }
}

#[derive(Clone, Debug)]
struct Tween<const N: usize> {
    from: [f64; N],
    target: [f64; N],
    value: [f64; N],
    elapsed: Duration,
    duration: Duration,
    easing: Easing,
}

impl<const N: usize> Tween<N> {
    fn new(from: [f64; N], target: [f64; N], duration: Duration, easing: Easing) -> Self {
        let value = if duration.is_zero() { target } else { from };
        Self {
            from,
            target,
            value,
            elapsed: Duration::ZERO,
            duration,
            easing,
        }
    }

    fn advance(&mut self, elapsed: Duration) -> bool {
        self.elapsed = self.elapsed.saturating_add(elapsed);
        if self.duration.is_zero() || self.elapsed >= self.duration {
            self.value = self.target;
            return false;
        }
        let progress = self
            .easing
            .sample(self.elapsed.as_secs_f64() / self.duration.as_secs_f64());
        for channel in 0..N {
            self.value[channel] =
                self.from[channel] + (self.target[channel] - self.from[channel]) * progress;
        }
        true
    }

    fn retarget(&mut self, target: [f64; N], duration: Duration, easing: Easing) {
        self.from = self.value;
        self.target = target;
        self.elapsed = Duration::ZERO;
        self.duration = duration;
        self.easing = easing;
        if duration.is_zero() {
            self.value = target;
        }
    }
}

#[derive(Clone, Debug)]
struct Spring<const N: usize> {
    value: [f64; N],
    target: [f64; N],
    velocity: [f64; N],
    options: SpringPhysics,
}

impl<const N: usize> Spring<N> {
    fn new(value: [f64; N], target: [f64; N], options: SpringPhysics) -> Self {
        Self {
            value,
            target,
            velocity: [0.0; N],
            options: sanitize_spring(options),
        }
    }

    fn advance(&mut self, elapsed: Duration) -> bool {
        let seconds = elapsed.as_secs_f64();
        if seconds <= 0.0 || !seconds.is_finite() {
            return !self.is_settled();
        }
        for channel in 0..N {
            let displacement = self.value[channel] - self.target[channel];
            let (displacement, velocity) =
                self.options
                    .sample(displacement, self.velocity[channel], seconds);
            self.value[channel] = self.target[channel] + displacement;
            self.velocity[channel] = velocity;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = [0.0; N];
            false
        } else {
            true
        }
    }

    fn is_settled(&self) -> bool {
        let physics = self.options;
        (0..N).all(|channel| {
            physics.at_rest(
                self.value[channel] - self.target[channel],
                self.velocity[channel],
            )
        })
    }
}

#[derive(Clone, Debug)]
enum Motion<const N: usize> {
    Tween(Tween<N>),
    Spring(Spring<N>),
}

impl<const N: usize> Motion<N> {
    fn value(&self) -> [f64; N] {
        match self {
            Self::Tween(motion) => motion.value,
            Self::Spring(motion) => motion.value,
        }
    }

    fn advance(&mut self, elapsed: Duration) -> bool {
        match self {
            Self::Tween(motion) => motion.advance(elapsed),
            Self::Spring(motion) => motion.advance(elapsed),
        }
    }
}

/// Compact generational storage which samples only active motions.
pub struct MotionArena<const N: usize> {
    motions: SlotMap<MotionId, MotionSlot<N>>,
    active: Vec<MotionId>,
}

struct MotionSlot<const N: usize> {
    motion: Motion<N>,
    // Membership is checked through the generational key; the list keeps
    // sampling and final notifications in activation order.
    active: bool,
}

impl<const N: usize> Default for MotionArena<N> {
    fn default() -> Self {
        Self {
            motions: SlotMap::with_key(),
            active: Vec::new(),
        }
    }
}

impl<const N: usize> MotionArena<N> {
    /// Insert a finite tween.
    pub fn insert_tween(
        &mut self,
        from: [f64; N],
        target: [f64; N],
        duration: Duration,
        easing: Easing,
    ) -> MotionId {
        let motion = Tween::new(from, target, duration, easing);
        let active = !duration.is_zero() && from != target;
        self.insert(Motion::Tween(motion), active)
    }

    /// Insert an analytic spring.
    pub fn insert_spring(
        &mut self,
        value: [f64; N],
        target: [f64; N],
        options: SpringPhysics,
    ) -> MotionId {
        let motion = Spring::new(value, target, options);
        let active = value != target;
        self.insert(Motion::Spring(motion), active)
    }

    fn insert(&mut self, motion: Motion<N>, active: bool) -> MotionId {
        let id = self.motions.insert(MotionSlot { motion, active });
        if active {
            self.active.push(id);
        }
        id
    }

    /// Current sampled value, or `None` for a stale handle.
    pub fn value(&self, id: MotionId) -> Option<[f64; N]> {
        self.motions.get(id).map(|slot| slot.motion.value())
    }

    /// Retarget a tween from its current sampled value.
    pub fn retarget_tween(
        &mut self,
        id: MotionId,
        target: [f64; N],
        duration: Duration,
        easing: Easing,
    ) -> bool {
        let Some(MotionSlot {
            motion: Motion::Tween(motion),
            active,
        }) = self.motions.get_mut(id)
        else {
            return false;
        };
        motion.retarget(target, duration, easing);
        Self::set_active(
            &mut self.active,
            id,
            active,
            !duration.is_zero() && motion.value != target,
        );
        true
    }

    /// Retarget a spring while preserving its current velocity.
    pub fn retarget_spring(
        &mut self,
        id: MotionId,
        target: [f64; N],
        options: SpringPhysics,
    ) -> bool {
        let Some(MotionSlot {
            motion: Motion::Spring(motion),
            active,
        }) = self.motions.get_mut(id)
        else {
            return false;
        };
        motion.target = target;
        motion.options = sanitize_spring(options);
        Self::set_active(&mut self.active, id, active, !motion.is_settled());
        true
    }

    fn set_active(tracks: &mut Vec<MotionId>, id: MotionId, active: &mut bool, next: bool) {
        if *active != next {
            *active = next;
            if next {
                tracks.push(id);
            } else {
                tracks.retain(|candidate| *candidate != id);
            }
        }
    }

    /// Advance active motions and return every value which must be repainted.
    /// The final exact target sample is included once.
    pub fn advance(&mut self, elapsed: Duration) -> Vec<MotionId> {
        let mut dirty = Vec::new();
        self.advance_into(elapsed, &mut dirty);
        dirty
    }

    /// Sample into caller-owned storage, retaining its capacity across frames.
    pub fn advance_into(&mut self, elapsed: Duration, dirty: &mut Vec<MotionId>) {
        dirty.clear();
        if elapsed.is_zero() {
            return;
        }
        dirty.extend_from_slice(&self.active);
        self.active.retain(|id| {
            let slot = &mut self.motions[*id];
            let running = slot.motion.advance(elapsed);
            if !running {
                slot.active = false;
            }
            running
        });
    }

    /// Remove a motion and invalidate its handle generation.
    pub fn remove(&mut self, id: MotionId) -> bool {
        let Some(slot) = self.motions.remove(id) else {
            return false;
        };
        if slot.active {
            self.active.retain(|candidate| *candidate != id);
        }
        true
    }

    /// Whether another animation frame is required.
    pub fn is_active(&self) -> bool {
        !self.active.is_empty()
    }

    /// Whether one live motion still requires frame sampling.
    pub fn is_running(&self, id: MotionId) -> bool {
        self.motions.get(id).is_some_and(|slot| slot.active)
    }

    /// Number of retained motions, including settled values.
    pub fn len(&self) -> usize {
        self.motions.len()
    }

    /// Whether no motions are retained.
    pub fn is_empty(&self) -> bool {
        self.motions.is_empty()
    }
}

/// A single self-contained animated scalar for hosts that inject time.
///
/// One `Animated` owns one value end to end: sampling is a pure function of
/// the injected instant (repeated samples at the same instant are equal, the
/// immediate-mode declaration pattern), retargets interpolate from the
/// current visual position, and reduced motion snaps to the target. Flights
/// are either finite tweens ([`retarget`](Self::retarget)) or analytic
/// damped springs ([`retarget_spring`](Self::retarget_spring)) that carry the
/// visible velocity across retargets. Use [`MotionArena`] when many channels
/// share one clock and one dirty list; use `Animated` when a handful of named
/// application values drive styles.
///
/// The caller injects time; `Animated` never reads a clock. The caller also
/// owns frame scheduling: report `active()` to the host's `has_anim`/deadline
/// so the window keeps presenting until the flight reaches its target.
///
/// ```
/// use plico_motion::{Animated, Easing};
/// use std::time::Duration;
///
/// // The host injects the current instant once per frame (e.g. FrameTime).
/// let frame = |ms: u64| Duration::from_millis(ms);
///
/// let mut sidebar = Animated::new(200.);
/// sidebar.retarget(frame(0), 72., frame(260), Easing::EaseOut);
///
/// // Declare the sampled value each frame...
/// assert_eq!(sidebar.value(frame(130)) as f32, 88.);
/// // ...and tell the host whether more frames are needed.
/// assert!(sidebar.active(frame(130)));
/// assert_eq!(sidebar.value(frame(260)), 72.);
/// assert!(!sidebar.active(frame(260)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
enum Flight {
    /// At rest on the target; no further frames needed.
    Rest,
    /// A finite tween from `from` toward the target.
    Tween {
        from: f64,
        start: Duration,
        duration: Duration,
        easing: Easing,
    },
    /// An analytic damped spring: displacement and initial velocity are
    /// solved exactly for any instant, so sampling stays pure.
    Spring {
        from: f64,
        velocity: f64,
        start: Duration,
        options: SpringPhysics,
        /// When the oscillator first satisfies the settle criterion; the
        /// frame loop can go idle instead of sampling forever.
        settle: Duration,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animated {
    target: f64,
    flight: Flight,
    reduced: bool,
}
impl Animated {
    /// Start at rest on `initial`.
    pub const fn new(initial: f64) -> Self {
        Self {
            target: initial,
            flight: Flight::Rest,
            reduced: false,
        }
    }
    /// Current sample at the injected instant. Reaches the exact target once
    /// the flight settles; reduced-motion retargets sit on it immediately.
    pub fn value(&self, now: Duration) -> f64 {
        match self.flight {
            Flight::Rest => self.target,
            Flight::Tween {
                from,
                start,
                duration,
                easing,
            } => {
                if from == self.target {
                    return self.target;
                }
                let progress = now.saturating_sub(start).as_secs_f64() / duration.as_secs_f64();
                if progress >= 1.0 {
                    self.target
                } else {
                    from + (self.target - from) * easing.sample(progress)
                }
            }
            Flight::Spring {
                from,
                velocity,
                start,
                options,
                settle,
            } => {
                if now.saturating_sub(start) >= settle {
                    return self.target;
                }
                let seconds = now.saturating_sub(start).as_secs_f64();
                let (displacement, _) = options.sample(from - self.target, velocity, seconds);
                self.target + displacement
            }
        }
    }
    /// The value this animation is heading toward.
    pub const fn target(&self) -> f64 {
        self.target
    }
    /// Shift the current coordinate and destination together, preserving velocity.
    pub fn shift(&mut self, delta: f64) {
        self.target += delta;
        match &mut self.flight {
            Flight::Tween { from, .. } | Flight::Spring { from, .. } => *from += delta,
            Flight::Rest => {}
        }
    }
    /// Analytic velocity at the injected instant, in units per second. Tween
    /// slopes use the exact easing derivative, so cross-mode retargets carry
    /// the visible momentum instead of restarting from zero.
    pub fn velocity_at(&self, now: Duration) -> f64 {
        match self.flight {
            Flight::Rest => 0.,
            Flight::Tween {
                from,
                start,
                duration,
                easing,
            } => {
                let progress = now.saturating_sub(start).as_secs_f64() / duration.as_secs_f64();
                if progress >= 1.0 || from == self.target {
                    return 0.;
                }
                (self.target - from) * easing.slope(progress) / duration.as_secs_f64()
            }
            Flight::Spring {
                from,
                velocity,
                start,
                options,
                settle,
            } => {
                if now.saturating_sub(start) >= settle {
                    return 0.;
                }
                let seconds = now.saturating_sub(start).as_secs_f64();
                options.sample(from - self.target, velocity, seconds).1
            }
        }
    }
    /// Jump to `value` and stop. Restarting sequences compose this with
    /// `retarget`: snap to the start point, then retarget to the goal.
    pub fn snap(&mut self, value: f64) {
        self.target = value;
        self.flight = Flight::Rest;
    }
    /// Retarget toward `target` over `duration`, interpolating from the value
    /// visible at `now`. An unchanged target keeps the current flight —
    /// declaring every frame is a no-op, so callers need no dedup state.
    /// Reduced motion (see [`set_reduced`](Self::set_reduced)) snaps instead.
    pub fn retarget(&mut self, now: Duration, target: f64, duration: Duration, easing: Easing) {
        if target == self.target {
            return;
        }
        let from = self.value(now);
        self.target = target;
        if self.reduced || duration.is_zero() || from == target {
            self.flight = Flight::Rest;
            return;
        }
        self.flight = Flight::Tween {
            from,
            start: now,
            duration,
            easing,
        };
    }
    /// Retarget toward `target` with an analytic damped spring, continuing
    /// from the value and velocity visible at `now`. Springs asymptotically
    /// settle; the finite settle deadline keeps frame scheduling bounded.
    /// Reduced motion snaps instead.
    pub fn retarget_spring(&mut self, now: Duration, target: f64, options: SpringPhysics) {
        if target == self.target {
            return;
        }
        let from = self.value(now);
        let velocity = self.velocity_at(now);
        self.target = target;
        if self.reduced || (from == target && velocity == 0.) {
            self.flight = Flight::Rest;
            return;
        }
        // Sanitize before solving the settle deadline: degenerate parameters
        // must produce the same flight the stored options will integrate.
        let options = sanitize_spring(options);
        let settle = spring_settle_deadline(from - target, velocity, options);
        self.flight = Flight::Spring {
            from,
            velocity,
            start: now,
            options,
            settle,
        };
    }
    /// Whether the flight is still in flight at `now`. Finite: the frame
    /// after the tween elapses (or the spring settles) reports false even if
    /// nobody sampled the final value.
    ///
    /// The comparison is elapsed-time based, exactly like
    /// [`value`](Self::value): both agree even when `start + duration` would
    /// overflow near `Duration::MAX`. The injected clock therefore only needs
    /// to represent times it can still subtract from; no additional
    /// clock-domain state exists here.
    pub fn active(&self, now: Duration) -> bool {
        match self.flight {
            Flight::Rest => false,
            Flight::Tween {
                start, duration, ..
            } => now.saturating_sub(start) < duration,
            Flight::Spring { start, settle, .. } => now.saturating_sub(start) < settle,
        }
    }
    /// Reduced-motion policy. Turning it on snaps any in-flight tween to its
    /// target; later retargets complete immediately until it is turned off.
    pub fn set_reduced(&mut self, reduced: bool) {
        if reduced && !self.reduced {
            self.snap(self.target);
        }
        self.reduced = reduced;
    }
}

/// Deterministically solve for when the oscillator first satisfies the
/// settle criterion: probe on an exponentially growing ladder, then binary
/// refine. Bounded by the cap so a pathological epsilon cannot request
/// frames forever.
fn spring_settle_deadline(displacement: f64, velocity: f64, options: SpringPhysics) -> Duration {
    const CAP: f64 = 10.;
    let settled = |seconds: f64| {
        let (displacement, velocity) = options.sample(displacement, velocity, seconds);
        options.at_rest(displacement, velocity)
    };
    if settled(0.) {
        return Duration::ZERO;
    }
    let mut low = 0.;
    let mut high = 0.016;
    while high < CAP && !settled(high) {
        low = high;
        high *= 2.;
    }
    high = high.min(CAP);
    for _ in 0..20 {
        let middle = (low + high) / 2.;
        if settled(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    Duration::from_secs_f64(high)
}

const IDENTITY_TRANSFORM: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransitionDescriptor {
    generation: u64,
    duration: f64,
    #[serde(default)]
    easing: TransitionEasing,
    from_transform: Option<[f64; 6]>,
    to_transform: Option<[f64; 6]>,
    from_opacity: Option<f64>,
    to_opacity: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum TransitionEasing {
    Linear,
    EaseInOut,
    #[default]
    EaseOut,
}

impl From<TransitionEasing> for Easing {
    fn from(value: TransitionEasing) -> Self {
        match value {
            TransitionEasing::Linear => Self::Linear,
            TransitionEasing::EaseInOut => Self::EaseInOut,
            TransitionEasing::EaseOut => Self::EaseOut,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpringDescriptor {
    #[serde(default = "default_response")]
    response: f64,
    #[serde(default = "default_damping_ratio")]
    damping: f64,
    #[serde(default = "default_epsilon")]
    epsilon: f64,
    #[serde(default)]
    mass: Option<f64>,
    #[serde(default)]
    stiffness: Option<f64>,
    target_transform: [f64; 6],
    #[serde(default)]
    target_opacity: Option<f64>,
    #[serde(default)]
    initial_transform: Option<[f64; 6]>,
    #[serde(default)]
    initial_opacity: Option<f64>,
    #[serde(default)]
    reduced_motion: bool,
}

fn default_response() -> f64 {
    0.5
}

fn default_damping_ratio() -> f64 {
    0.82
}

fn default_epsilon() -> f64 {
    0.001
}

impl SpringDescriptor {
    fn options(self) -> SpringPhysics {
        let mass = self.mass.unwrap_or(1.0);
        let response = if self.response.is_finite() && self.response > 0.0 {
            self.response
        } else {
            default_response()
        };
        let frequency = std::f64::consts::TAU / response;
        let stiffness = self.stiffness.unwrap_or(mass * frequency * frequency);
        let damping = if self.damping.is_finite() && self.damping >= 0.0 {
            2.0 * self.damping * (stiffness * mass).sqrt()
        } else {
            2.0 * default_damping_ratio() * (stiffness * mass).sqrt()
        };
        SpringPhysics {
            mass,
            stiffness,
            damping,
            precision: self.epsilon,
        }
    }
}

#[derive(Default)]
struct NodeMotion {
    transform: Option<MotionId>,
    opacity: Option<MotionId>,
    transition_generation: Option<u64>,
    completion_pending: bool,
    spring: bool,
}

/// Renderer values produced for one retained node.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionSample {
    /// Affine transform sampled after authored and runtime transforms.
    pub transform: Option<[f32; 6]>,
    /// Opacity multiplier sampled after authored opacity.
    pub opacity: Option<f32>,
}

/// A finite motion which completed during the latest advance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionCompletion<K> {
    /// Stable renderer node identity.
    pub node: K,
    /// Generation supplied by the transition author.
    pub generation: u64,
}

/// Built-in renderer motion algorithms accepted by [`MotionSystem`].
///
/// Adding a new algorithm extends this dispatch point while retaining the
/// same node ownership, sampling and completion lifecycle.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MotionKind {
    /// Finite duration and easing curve.
    Transition,
    /// Analytic damped spring which can preserve velocity while retargeting.
    Spring,
}

/// Host-independent retained motion state keyed by renderer node identity.
///
/// Hosts supply elapsed time and consume samples. Parsing, retargeting and
/// completion semantics live here so native and browser renderers can share
/// future motion kinds without duplicating their lifecycle code.
pub struct MotionSystem<K> {
    transforms: MotionArena<6>,
    opacities: MotionArena<1>,
    nodes: HashMap<K, NodeMotion>,
    samples: HashMap<K, MotionSample>,
}

impl<K> Default for MotionSystem<K> {
    fn default() -> Self {
        Self {
            transforms: MotionArena::default(),
            opacities: MotionArena::default(),
            nodes: HashMap::new(),
            samples: HashMap::new(),
        }
    }
}

impl<K> MotionSystem<K>
where
    K: Copy + Eq + Hash,
{
    /// Parse and install a tagged motion descriptor from the shared protocol.
    pub fn set_json(&mut self, node: K, json: &str) -> Result<(), String> {
        #[derive(Deserialize)]
        struct TaggedMotion {
            kind: MotionKind,
        }

        let tagged: TaggedMotion = serde_json::from_str(json).map_err(|error| error.to_string())?;
        self.set(node, tagged.kind, json)
    }

    /// Install or retarget one built-in motion kind.
    pub fn set(&mut self, node: K, kind: MotionKind, json: &str) -> Result<(), String> {
        match kind {
            MotionKind::Transition => self.set_transition(node, json),
            MotionKind::Spring => self.set_spring(node, json),
        }
    }

    /// Install or replace a finite transition described by the JS contract.
    pub fn set_transition(&mut self, node: K, json: &str) -> Result<(), String> {
        let descriptor: TransitionDescriptor =
            serde_json::from_str(json).map_err(|error| error.to_string())?;
        if !descriptor.duration.is_finite() || descriptor.duration < 0.0 {
            return Err("transition duration must be a finite non-negative number".into());
        }
        validate_optional_matrix(descriptor.from_transform)?;
        validate_optional_matrix(descriptor.to_transform)?;
        validate_optional_scalar(descriptor.from_opacity, "fromOpacity")?;
        validate_optional_scalar(descriptor.to_opacity, "toOpacity")?;

        let previous = self.sample(node);
        self.remove(node);
        let duration = Duration::from_secs_f64(descriptor.duration);
        let easing = descriptor.easing.into();
        let mut motion = NodeMotion {
            transition_generation: Some(descriptor.generation),
            completion_pending: true,
            ..NodeMotion::default()
        };
        if descriptor.from_transform.is_some() || descriptor.to_transform.is_some() {
            let from = descriptor
                .from_transform
                .or(previous.transform.map(|value| value.map(f64::from)))
                .unwrap_or(IDENTITY_TRANSFORM);
            let target = descriptor.to_transform.unwrap_or(IDENTITY_TRANSFORM);
            motion.transform = Some(self.transforms.insert_tween(from, target, duration, easing));
        }
        if descriptor.from_opacity.is_some() || descriptor.to_opacity.is_some() {
            let from = descriptor
                .from_opacity
                .or(previous.opacity.map(f64::from))
                .unwrap_or(1.0);
            let target = descriptor.to_opacity.unwrap_or(1.0);
            motion.opacity = Some(
                self.opacities
                    .insert_tween([from], [target], duration, easing),
            );
        }
        self.nodes.insert(node, motion);
        self.sample_node(node);
        Ok(())
    }

    /// Install or retarget an analytic spring described by the JS contract.
    pub fn set_spring(&mut self, node: K, json: &str) -> Result<(), String> {
        let descriptor: SpringDescriptor =
            serde_json::from_str(json).map_err(|error| error.to_string())?;
        validate_matrix(descriptor.target_transform)?;
        validate_optional_matrix(descriptor.initial_transform)?;
        validate_optional_scalar(descriptor.target_opacity, "targetOpacity")?;
        validate_optional_scalar(descriptor.initial_opacity, "initialOpacity")?;
        let options = descriptor.options();
        let previous = self.sample(node);

        if descriptor.reduced_motion {
            self.remove(node);
            let transform = self.transforms.insert_spring(
                descriptor.target_transform,
                descriptor.target_transform,
                options,
            );
            let opacity = descriptor
                .target_opacity
                .map(|target| self.opacities.insert_spring([target], [target], options));
            self.nodes.insert(
                node,
                NodeMotion {
                    transform: Some(transform),
                    opacity,
                    spring: true,
                    ..NodeMotion::default()
                },
            );
            self.sample_node(node);
            return Ok(());
        }

        if let Some(current) = self.nodes.get_mut(&node)
            && current.spring
        {
            if let Some(id) = current.transform {
                self.transforms
                    .retarget_spring(id, descriptor.target_transform, options);
            }
            match (current.opacity, descriptor.target_opacity) {
                (Some(id), Some(target)) => {
                    self.opacities.retarget_spring(id, [target], options);
                }
                (None, Some(target)) => {
                    let from = previous.opacity.map(f64::from).unwrap_or(1.0);
                    current.opacity = Some(self.opacities.insert_spring([from], [target], options));
                }
                _ => {}
            }
            self.sample_node(node);
            return Ok(());
        }

        self.remove(node);
        let from = descriptor
            .initial_transform
            .or(previous.transform.map(|value| value.map(f64::from)))
            .unwrap_or(IDENTITY_TRANSFORM);
        let transform = self
            .transforms
            .insert_spring(from, descriptor.target_transform, options);
        let opacity = descriptor.target_opacity.map(|target| {
            let from = descriptor
                .initial_opacity
                .or(previous.opacity.map(f64::from))
                .unwrap_or(1.0);
            self.opacities.insert_spring([from], [target], options)
        });
        self.nodes.insert(
            node,
            NodeMotion {
                transform: Some(transform),
                opacity,
                spring: true,
                ..NodeMotion::default()
            },
        );
        self.sample_node(node);
        Ok(())
    }

    /// Remove every retained motion and sample for one node.
    pub fn remove(&mut self, node: K) {
        if let Some(motion) = self.nodes.remove(&node) {
            if let Some(id) = motion.transform {
                self.transforms.remove(id);
            }
            if let Some(id) = motion.opacity {
                self.opacities.remove(id);
            }
        }
        self.samples.remove(&node);
    }

    /// Advance all active tracks and report newly completed transitions.
    pub fn advance(&mut self, elapsed: Duration) -> Vec<MotionCompletion<K>> {
        self.transforms.advance(elapsed);
        self.opacities.advance(elapsed);
        let nodes = self.nodes.keys().copied().collect::<Vec<_>>();
        let mut completed = Vec::new();
        for node in nodes {
            self.sample_node(node);
            let Some(motion) = self.nodes.get_mut(&node) else {
                continue;
            };
            let running = motion
                .transform
                .is_some_and(|id| self.transforms.is_running(id))
                || motion
                    .opacity
                    .is_some_and(|id| self.opacities.is_running(id));
            if !running
                && motion.completion_pending
                && let Some(generation) = motion.transition_generation
            {
                motion.completion_pending = false;
                completed.push(MotionCompletion { node, generation });
            }
        }
        completed
    }

    /// Current renderer values for a node, or an empty sample when unanimated.
    pub fn sample(&self, node: K) -> MotionSample {
        self.samples.get(&node).copied().unwrap_or_default()
    }

    /// Snapshot all nodes currently owned by the motion system.
    pub fn samples(&self) -> Vec<(K, MotionSample)> {
        self.nodes
            .keys()
            .map(|node| (*node, self.sample(*node)))
            .collect()
    }

    /// Whether another animation frame is required.
    pub fn is_active(&self) -> bool {
        self.transforms.is_active() || self.opacities.is_active()
    }

    fn sample_node(&mut self, node: K) {
        let Some(motion) = self.nodes.get(&node) else {
            return;
        };
        let sample = MotionSample {
            transform: motion
                .transform
                .and_then(|id| self.transforms.value(id))
                .map(|value| value.map(|value| value as f32)),
            opacity: motion
                .opacity
                .and_then(|id| self.opacities.value(id))
                .map(|value| value[0] as f32),
        };
        self.samples.insert(node, sample);
    }
}

fn validate_matrix(value: [f64; 6]) -> Result<(), String> {
    if value.into_iter().all(f64::is_finite) {
        Ok(())
    } else {
        Err("motion transform must contain only finite numbers".into())
    }
}

fn validate_optional_matrix(value: Option<[f64; 6]>) -> Result<(), String> {
    value.map_or(Ok(()), validate_matrix)
}

fn validate_optional_scalar(value: Option<f64>, name: &str) -> Result<(), String> {
    if value.is_none_or(f64::is_finite) {
        Ok(())
    } else {
        Err(format!("motion {name} must be finite"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(left: f64, right: f64, epsilon: f64) {
        assert!((left - right).abs() <= epsilon, "{left} != {right}");
    }

    #[test]
    fn bulk_retarget_reports_active_tracks_in_insertion_order() {
        let duration = Duration::from_millis(200);
        let frame = Duration::from_millis(8);
        for tracks in [128, 2048, 8192] {
            let mut arena = MotionArena::<43>::default();
            let ids: Vec<_> = (0..tracks)
                .map(|_| arena.insert_tween([0.; 43], [0.; 43], duration, Easing::EaseInOut))
                .collect();
            let mut dirty = Vec::new();
            for target in [1., -1., 1.] {
                for &id in &ids {
                    arena.retarget_tween(id, [target; 43], duration, Easing::EaseInOut);
                }
                arena.advance_into(frame, &mut dirty);
                assert_eq!(dirty, ids);
            }
        }
    }

    #[test]
    fn animated_samples_are_pure_and_reach_the_exact_target() {
        let mut animated = Animated::new(0.);
        animated.retarget(
            Duration::ZERO,
            10.,
            Duration::from_millis(100),
            Easing::Linear,
        );
        approx(animated.value(Duration::from_millis(40)), 4.0, 1e-12);
        // Repeated samples at one instant do not advance the animation.
        assert_eq!(
            animated.value(Duration::from_millis(40)),
            animated.value(Duration::from_millis(40))
        );
        assert!(animated.active(Duration::from_millis(40)));
        assert_eq!(animated.value(Duration::from_millis(100)), 10.);
        assert!(!animated.active(Duration::from_millis(100)));
    }

    #[test]
    fn animated_retargets_from_the_visible_value_and_equal_targets_are_no_ops() {
        let mut animated = Animated::new(0.);
        animated.retarget(
            Duration::ZERO,
            100.,
            Duration::from_millis(100),
            Easing::Linear,
        );
        let mid = animated.value(Duration::from_millis(50));
        approx(mid, 50.0, 1e-12);
        // Re-declaring the same target every frame must not restart the
        // flight: the value at the retarget instant is unchanged.
        animated.retarget(
            Duration::from_millis(50),
            100.,
            Duration::from_millis(100),
            Easing::Linear,
        );
        assert_eq!(animated.value(Duration::from_millis(50)), mid);
        assert!(animated.active(Duration::from_millis(50)));
        assert!(!animated.active(Duration::from_millis(100)));

        // A mid-flight retarget to a different goal continues from the
        // visible value, not from the original `from`.
        let mut animated = Animated::new(0.);
        animated.retarget(
            Duration::ZERO,
            100.,
            Duration::from_millis(100),
            Easing::Linear,
        );
        animated.retarget(
            Duration::from_millis(50),
            150.,
            Duration::from_millis(100),
            Easing::Linear,
        );
        // Continuity: the first sample after the retarget is the value that
        // was visible just before it.
        approx(animated.value(Duration::from_millis(50)), 50.0, 1e-12);
        // The new flight is 50 -> 150 over 100ms: halfway is exactly 100.
        approx(animated.value(Duration::from_millis(100)), 100.0, 1e-12);
        assert_eq!(animated.value(Duration::from_millis(150)), 150.);
        assert!(!animated.active(Duration::from_millis(150)));
    }

    #[test]
    fn animated_stays_active_near_the_duration_maximum() {
        // start + duration would overflow Duration::MAX; the elapsed-time
        // comparison in active() must agree with value() there.
        let start = Duration::MAX - Duration::from_millis(10);
        let mut animated = Animated::new(0.);
        animated.retarget(start, 10., Duration::from_millis(20), Easing::Linear);
        let now = Duration::MAX;
        approx(animated.value(now), 5.0, 1e-9);
        assert!(
            animated.active(now),
            "the tween is halfway, yet start.saturating_add(duration) saturated"
        );
    }

    #[test]
    fn animated_spring_overshoots_settles_exactly_and_returns_to_idle() {
        // Clearly underdamped (zeta = 0.4): the flight must overshoot the
        // target before settling on it exactly.
        let bouncy = SpringPhysics {
            mass: 1.,
            stiffness: 100.,
            damping: 8.,
            precision: 0.001,
        };
        let mut animated = Animated::new(0.);
        animated.retarget_spring(Duration::ZERO, 100., bouncy);
        assert!(animated.active(Duration::ZERO));
        // First overshoot: comfortably past the target.
        assert!(
            animated.value(Duration::from_millis(300)) > 110.,
            "underdamped spring must overshoot: {}",
            animated.value(Duration::from_millis(300))
        );
        // The settle deadline is finite; past it the value is exact.
        let late = Duration::from_secs(6);
        assert!(!animated.active(late));
        assert_eq!(animated.value(late), 100.);
        // Declaring the same target at rest stays a no-op.
        animated.retarget_spring(late, 100., bouncy);
        assert!(!animated.active(late));
    }

    #[test]
    fn animated_spring_retarget_carries_the_visible_velocity() {
        let bouncy = SpringPhysics {
            mass: 1.,
            stiffness: 100.,
            damping: 8.,
            precision: 0.001,
        };
        let mut carried = Animated::new(0.);
        carried.retarget_spring(Duration::ZERO, 100., bouncy);
        let at_handoff = Duration::from_millis(200);
        let visible = carried.value(at_handoff);
        // Retarget mid-flight: the new flight continues from the visible
        // value with the visible velocity.
        carried.retarget_spring(at_handoff, 200., bouncy);
        assert_eq!(carried.value(at_handoff), visible);
        assert!(carried.active(at_handoff));
        // A from-rest spring over the same distance moves slower: the
        // carried momentum must show up 50ms later.
        let mut from_rest = Animated::new(visible);
        from_rest.retarget_spring(at_handoff, 200., bouncy);
        let later = at_handoff + Duration::from_millis(50);
        assert!(
            carried.value(later) > from_rest.value(later),
            "carried velocity must outpace a from-rest retarget: {} vs {}",
            carried.value(later),
            from_rest.value(later)
        );
        // Both settle on the exact target.
        let late = Duration::from_secs(8);
        assert_eq!(carried.value(late), 200.);
        assert!(!carried.active(late));
    }

    #[test]
    fn animated_tween_to_spring_handoff_carries_the_tween_momentum() {
        let bouncy = SpringPhysics {
            mass: 1.,
            stiffness: 100.,
            damping: 8.,
            precision: 0.001,
        };
        // A linear tween at 1000 units/s hands off to a spring mid-flight:
        // the momentum must be visible as continued upward motion.
        let mut animated = Animated::new(0.);
        animated.retarget(
            Duration::ZERO,
            100.,
            Duration::from_millis(100),
            Easing::Linear,
        );
        let at_handoff = Duration::from_millis(50);
        assert_eq!(animated.value(at_handoff), 50.);
        animated.retarget_spring(at_handoff, 0., bouncy);
        assert_eq!(
            animated.value(at_handoff),
            50.,
            "handoff must not teleport the visible value"
        );
        assert!(
            animated.value(at_handoff + Duration::from_millis(5)) > 50.,
            "the tween's velocity must carry into the spring"
        );
        // And the spring still lands back on the new target exactly.
        let late = Duration::from_secs(6);
        assert_eq!(animated.value(late), 0.);
        assert!(!animated.active(late));
    }

    #[test]
    fn animated_spring_keeps_momentum_when_it_retargets_at_the_new_goal() {
        let ms = Duration::from_millis;
        let mut animated = Animated::new(0.);
        animated.retarget(Duration::ZERO, 100., ms(100), Easing::Linear);
        let handoff = ms(50);
        animated.retarget_spring(handoff, 50., SpringPhysics::default());

        assert_eq!(animated.value(handoff), 50.);
        assert_eq!(animated.velocity_at(handoff), 1000.);
        assert!(animated.value(ms(55)) > 50.);
        assert_eq!(animated.value(ms(5000)), 50.);
        assert!(!animated.active(ms(5000)));
    }

    #[test]
    fn animated_spring_reduced_motion_and_degenerate_options_stay_bounded() {
        let bouncy = SpringPhysics {
            mass: 1.,
            stiffness: 100.,
            damping: 8.,
            precision: 0.001,
        };
        // Reduced motion completes springs immediately.
        let mut animated = Animated::new(0.);
        animated.set_reduced(true);
        animated.retarget_spring(Duration::ZERO, 100., bouncy);
        assert_eq!(animated.value(Duration::ZERO), 100.);
        assert!(!animated.active(Duration::ZERO));

        // Degenerate parameters fall back to the sanitized defaults instead
        // of panicking or dividing by zero.
        animated.set_reduced(false);
        animated.snap(0.);
        let degenerate = SpringPhysics {
            mass: 0.,
            stiffness: f64::NAN,
            damping: -1.,
            precision: 0.001,
        };
        animated.retarget_spring(Duration::ZERO, 100., degenerate);
        assert!(animated.active(Duration::ZERO));
        let late = Duration::from_secs(4);
        assert_eq!(
            animated.value(late),
            100.,
            "sanitized defaults still settle"
        );
        assert!(!animated.active(late));

        // An epsilon too small to ever satisfy settles at the deadline cap:
        // the value is exact there and no frames are requested afterwards.
        let never = SpringPhysics {
            mass: 1.,
            stiffness: 100.,
            damping: 8.,
            precision: 1e-20,
        };
        animated.snap(0.);
        animated.retarget_spring(Duration::ZERO, 100., never);
        assert!(animated.active(Duration::from_secs(9)));
        assert!(!animated.active(Duration::from_secs(11)));
        assert_eq!(animated.value(Duration::from_secs(11)), 100.);
    }

    #[test]
    fn animated_reduced_motion_snaps_and_snap_stops_the_flight() {
        let mut animated = Animated::new(0.);
        animated.retarget(
            Duration::ZERO,
            100.,
            Duration::from_millis(100),
            Easing::EaseOut,
        );
        animated.set_reduced(true);
        assert_eq!(animated.value(Duration::from_millis(10)), 100.);
        assert!(!animated.active(Duration::from_millis(10)));
        // Retargets under reduced motion complete immediately...
        animated.retarget(
            Duration::from_millis(20),
            0.,
            Duration::from_millis(100),
            Easing::EaseOut,
        );
        assert_eq!(animated.value(Duration::from_millis(20)), 0.);
        // ...and the policy is reversible.
        animated.set_reduced(false);
        animated.retarget(
            Duration::from_millis(30),
            100.,
            Duration::from_millis(100),
            Easing::EaseOut,
        );
        assert!(animated.active(Duration::from_millis(30)));
        animated.snap(42.);
        assert_eq!(animated.value(Duration::from_millis(31)), 42.);
        assert!(!animated.active(Duration::from_millis(31)));
    }

    #[test]
    fn tween_retargets_from_the_current_sample_and_finishes_exactly() {
        let mut arena = MotionArena::<1>::default();
        let id = arena.insert_tween([0.0], [10.0], Duration::from_millis(100), Easing::Linear);
        assert_eq!(arena.advance(Duration::from_millis(40)), [id]);
        approx(arena.value(id).unwrap()[0], 4.0, 1e-12);
        assert!(arena.retarget_tween(id, [0.0], Duration::from_millis(40), Easing::Linear));
        arena.advance(Duration::from_millis(20));
        approx(arena.value(id).unwrap()[0], 2.0, 1e-12);
        assert_eq!(arena.advance(Duration::from_secs(1)), [id]);
        assert_eq!(arena.value(id), Some([0.0]));
        assert!(!arena.is_active());
    }

    #[test]
    fn active_membership_tracks_snap_settle_reactivation_and_removal() {
        let mut arena = MotionArena::<1>::default();
        let duration = Duration::from_millis(100);
        let tween = arena.insert_tween([0.], [1.], duration, Easing::Linear);
        let spring = arena.insert_spring([0.], [1.], SpringPhysics::default());
        assert!(arena.retarget_tween(tween, [2.], Duration::ZERO, Easing::Linear));
        assert!(!arena.is_running(tween));
        assert_eq!(arena.value(tween), Some([2.]));
        assert!(arena.retarget_spring(spring, [0.], SpringPhysics::default()));
        assert!(!arena.is_active());

        assert!(arena.retarget_spring(spring, [2.], SpringPhysics::default()));
        assert!(arena.retarget_tween(tween, [3.], duration, Easing::Linear));
        assert!(arena.retarget_tween(tween, [4.], duration, Easing::Linear));
        assert_eq!(arena.advance(duration), [spring, tween]);
        assert_eq!(arena.value(tween), Some([4.]));
        assert!(!arena.is_running(tween));
        assert!(arena.is_running(spring));

        assert!(arena.remove(spring));
        let replacement = arena.insert_spring([0.], [1.], SpringPhysics::default());
        assert!(!arena.is_running(spring));
        assert!(!arena.retarget_spring(spring, [3.], SpringPhysics::default()));
        assert_ne!(spring, replacement);
        assert!(arena.is_running(replacement));
        assert_eq!(arena.advance(duration), [replacement]);
    }

    #[test]
    fn spring_is_independent_of_frame_partitioning() {
        let options = SpringPhysics {
            stiffness: 210.0,
            damping: 18.0,
            ..SpringPhysics::default()
        };
        let mut one = MotionArena::<1>::default();
        let mut many = MotionArena::<1>::default();
        let one_id = one.insert_spring([0.0], [100.0], options);
        let many_id = many.insert_spring([0.0], [100.0], options);
        one.advance(Duration::from_millis(160));
        for _ in 0..10 {
            many.advance(Duration::from_millis(16));
        }
        approx(
            one.value(one_id).unwrap()[0],
            many.value(many_id).unwrap()[0],
            1e-9,
        );
    }

    #[test]
    fn retargeted_spring_preserves_velocity() {
        let mut arena = MotionArena::<1>::default();
        let id = arena.insert_spring([0.0], [100.0], SpringPhysics::default());
        arena.advance(Duration::from_millis(80));
        let before = arena.value(id).unwrap()[0];
        assert!(arena.retarget_spring(id, [-20.0], SpringPhysics::default()));
        arena.advance(Duration::from_millis(1));
        let after = arena.value(id).unwrap()[0];
        assert!(after > before, "velocity was discarded at retarget");
    }

    #[test]
    fn all_damping_regimes_converge_and_stale_ids_are_rejected() {
        for damping in [4.0, 20.0, 60.0] {
            let mut arena = MotionArena::<2>::default();
            let id = arena.insert_spring(
                [10.0, -5.0],
                [0.0, 2.0],
                SpringPhysics {
                    stiffness: 100.0,
                    damping,
                    ..SpringPhysics::default()
                },
            );
            for _ in 0..1_000 {
                arena.advance(Duration::from_millis(16));
                if !arena.is_active() {
                    break;
                }
            }
            assert_eq!(arena.value(id), Some([0.0, 2.0]));
            assert!(arena.remove(id));
            assert_eq!(arena.value(id), None);
        }
    }

    #[test]
    fn invalid_spring_options_are_sanitized() {
        let mut arena = MotionArena::<1>::default();
        let id = arena.insert_spring(
            [0.0],
            [1.0],
            SpringPhysics {
                mass: f64::NAN,
                stiffness: -1.0,
                damping: f64::INFINITY,
                precision: 0.0,
            },
        );
        arena.advance(Duration::from_millis(16));
        assert!(arena.value(id).unwrap()[0].is_finite());
    }

    #[test]
    fn motion_system_owns_transition_lifecycle_and_completion() {
        let mut system = MotionSystem::<u32>::default();
        system
            .set(
                42,
                MotionKind::Transition,
                r#"{
                    "generation": 9,
                    "duration": 0.1,
                    "easing": "linear",
                    "fromTransform": [1, 0, 0, 1, 0, 0],
                    "toTransform": [1, 0, 0, 1, 20, 10],
                    "fromOpacity": 0,
                    "toOpacity": 1
                }"#,
            )
            .unwrap();
        assert!(system.advance(Duration::from_millis(50)).is_empty());
        assert_eq!(
            system.sample(42),
            MotionSample {
                transform: Some([1.0, 0.0, 0.0, 1.0, 10.0, 5.0]),
                opacity: Some(0.5),
            }
        );
        assert_eq!(
            system.advance(Duration::from_millis(50)),
            [MotionCompletion {
                node: 42,
                generation: 9,
            }]
        );
        assert!(!system.is_active());
    }

    #[test]
    fn motion_system_retargets_springs_without_resetting_velocity() {
        let mut system = MotionSystem::<u32>::default();
        system
            .set(
                1,
                MotionKind::Spring,
                r#"{
                    "response": 0.4,
                    "damping": 0.7,
                    "initialTransform": [1, 0, 0, 1, 0, 0],
                    "targetTransform": [1, 0, 0, 1, 100, 0]
                }"#,
            )
            .unwrap();
        system.advance(Duration::from_millis(80));
        let before = system.sample(1).transform.unwrap()[4];
        system
            .set(
                1,
                MotionKind::Spring,
                r#"{
                    "response": 0.4,
                    "damping": 0.7,
                    "targetTransform": [1, 0, 0, 1, -20, 0]
                }"#,
            )
            .unwrap();
        system.advance(Duration::from_millis(1));
        assert!(system.sample(1).transform.unwrap()[4] > before);
    }

    #[test]
    fn reduced_motion_uses_the_same_sampling_path_without_frames() {
        let mut system = MotionSystem::<u32>::default();
        system
            .set(
                7,
                MotionKind::Spring,
                r#"{
                    "targetTransform": [1, 0, 0, 1, 42, 8],
                    "targetOpacity": 0.25,
                    "reducedMotion": true
                }"#,
            )
            .unwrap();
        assert!(!system.is_active());
        assert_eq!(
            system.sample(7),
            MotionSample {
                transform: Some([1.0, 0.0, 0.0, 1.0, 42.0, 8.0]),
                opacity: Some(0.25),
            }
        );
    }

    #[test]
    fn value_motion_store_samples_tweens_and_invalidates_handles() {
        let mut store = ValueMotionStore::default();
        let id = store
            .create_json(r#"{"kind":"tween","duration":1,"easing":"linear"}"#)
            .unwrap();
        assert_eq!(
            store.sample(id, 0.25),
            Some(ValueMotionSample {
                value: 0.25,
                velocity: 0.0,
                done: false,
            })
        );
        assert!(store.sample(id, 1.0).unwrap().done);
        assert!(store.remove(id));
        assert_eq!(store.sample(id, 1.0), None);
    }

    #[test]
    fn value_bezier_descriptors_share_native_curve_validation_and_endpoints() {
        let mut store = ValueMotionStore::default();
        let id = store
            .create_json(r#"{"kind":"tween","duration":1,"easing":{"cubicBezier":[0,0,0,1]}}"#)
            .unwrap();
        assert_eq!(store.sample(id, 0.).unwrap().value, 0.);
        assert!((store.sample(id, 0.125).unwrap().value - 0.5).abs() < 1e-10);
        assert_eq!(store.sample(id, 1.).unwrap().value, 1.);
        assert!(
            store
                .create_json(r#"{"kind":"tween","duration":1,"easing":{"cubicBezier":[0,0,2,1]}}"#)
                .is_err()
        );
    }

    #[test]
    fn value_spring_overshoots_and_settles_at_exact_target() {
        let mut store = ValueMotionStore::default();
        let id = store
            .create_json(
                r#"{"kind":"spring","stiffness":120,"damping":8,"mass":1,"velocity":0,"restDelta":0.001,"restSpeed":0.01}"#,
            )
            .unwrap();
        assert!(store.sample(id, 0.3).unwrap().value > 1.0);
        assert_eq!(store.sample(id, 3.0).unwrap().value, 1.0);
        assert!(store.sample(id, 3.0).unwrap().done);
    }
}
