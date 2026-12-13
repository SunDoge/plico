use std::time::Duration;

use super::SpringPhysics;
use crate::Easing;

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

/// A single self-contained animated scalar for hosts that inject time.
///
/// One `Animated` owns one value end to end: sampling is a pure function of
/// the injected instant (repeated samples at the same instant are equal, the
/// immediate-mode declaration pattern), retargets interpolate from the
/// current visual position, and reduced motion snaps to the target. Flights
/// are either finite tweens ([`retarget`](Self::retarget)) or analytic
/// damped springs ([`retarget_spring`](Self::retarget_spring)) that carry the
/// visible velocity across retargets.
///
/// The caller injects time; `Animated` never reads a clock. The caller also
/// owns frame scheduling: report `active()` to the host's `has_anim`/deadline
/// so the window keeps presenting until the flight reaches its target.
///
/// ```
/// use plico::{Animated, Easing};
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

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(left: f64, right: f64, epsilon: f64) {
        assert!((left - right).abs() <= epsilon, "{left} != {right}");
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
}
