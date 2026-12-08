//! Fixed-step loop and interpolated drawing adapted from MyGO plugins/game/game.go.
use crate::Input;
use plico::drawing::{Drawing, Rect};
use std::time::Duration;

/// Default number of simulation updates per second.
pub const RATE: u32 = 60;

/// Simulation and presentation of a view. Hold a game's world in application
/// state; each mounted view owns its timing and input independently.
pub trait Game {
    /// Advance one fixed simulation tick.
    fn update(&mut self, input: &Input);
    /// Paint in local coordinates. Alpha is the fraction of the next tick
    /// elapsed; interpolate previous and current simulation positions with it.
    fn draw(&mut self, drawing: &mut Drawing, viewport: Rect, alpha: f64);
    /// Simulation rate. Zero selects the default 60 Hz.
    fn rate(&self) -> u32 {
        RATE
    }
}

/// Fixed-step simulation clock driven by the host frame time.
#[derive(Default)]
pub struct GameClock {
    last: Option<Duration>,
    lag: Duration,
}
impl GameClock {
    pub fn advance(&mut self, game: &mut impl Game, input: &mut Input, now: Duration) -> f64 {
        let rate = match game.rate() {
            0 => RATE,
            r => r,
        };
        let step = Duration::from_nanos((1_000_000_000 / u64::from(rate)).max(1));
        if let Some(last) = self.last {
            self.lag += now.saturating_sub(last).min(Duration::from_millis(250));
        }
        self.last = Some(now);
        while self.lag >= step {
            game.update(input);
            input.step();
            self.lag -= step;
        }
        self.lag.as_secs_f64() / step.as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Counter {
        steps: u32,
        rate: u32,
    }
    impl Game for Counter {
        fn rate(&self) -> u32 {
            self.rate
        }
        fn update(&mut self, _: &Input) {
            self.steps += 1;
        }
        fn draw(&mut self, _: &mut Drawing, _: Rect, _: f64) {}
    }
    #[test]
    fn fixed_rate_and_alpha_are_independent_of_display_cadence() {
        for interval in [20_000, 6_250, 1_000, 100] {
            let mut game = Counter::default();
            let mut timing = GameClock::default();
            let mut input = Input::default();
            let mut previous = 0.;
            for i in 0..=1_000_000 / interval {
                let steps = game.steps;
                let alpha =
                    timing.advance(&mut game, &mut input, Duration::from_micros(i * interval));
                assert!((0.0..1.0).contains(&alpha));
                if i > 0 && steps == game.steps {
                    assert!(alpha > previous);
                }
                previous = alpha;
            }
            assert_eq!(game.steps, RATE);
        }
    }
    #[test]
    fn custom_rate_duplicate_frame_backwards_clock_and_catchup() {
        let mut t = GameClock::default();
        let mut g = Counter {
            rate: 120,
            steps: 0,
        };
        let mut i = Input::default();
        assert_eq!(t.advance(&mut g, &mut i, Duration::ZERO), 0.);
        let tenth = Duration::from_millis(100);
        let alpha = t.advance(&mut g, &mut i, tenth);
        assert_eq!(g.steps, 12);
        assert_eq!(t.advance(&mut g, &mut i, tenth), alpha);
        assert_eq!(t.advance(&mut g, &mut i, Duration::ZERO), alpha);
        t.advance(&mut g, &mut i, Duration::from_secs(10));
        assert_eq!(g.steps, 42);
    }
}
