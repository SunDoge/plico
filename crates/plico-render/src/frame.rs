// Adapted from MyGO plugins/render/frame.go at 13a0b3e7 (MIT).
use crate::{Curve, Interpolation, interpolate, interpolate_color};
use plico::{Color, Layout, Position, SpringOptions, Theme, UiContext, prelude::column};
use std::time::Duration;

pub(crate) const DEFAULT_FPS: f64 = 30.;

/// One deterministic frame of a composition or sequence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame<'a> {
    pub(crate) recording: Option<crate::audio::Recording<'a>>,
    pub index: i64,
    pub count: u64,
    pub fps: f64,
    subframe: f64,
}

impl Frame<'_> {
    pub fn new(index: i64, count: u64, fps: f64) -> Self {
        Self {
            index,
            count,
            fps: if fps.is_finite() && fps > 0. {
                fps
            } else {
                DEFAULT_FPS
            },
            subframe: 0.,
            recording: None,
        }
    }

    pub(crate) fn sampled(index: i64, count: u64, fps: f64, subframe: f64) -> Self {
        Self {
            subframe,
            ..Self::new(index, count, fps)
        }
    }

    pub fn exact(self) -> f64 {
        self.index as f64 + self.subframe
    }

    /// Nonnegative elapsed time for the Plico clock. Use [`Self::seconds`]
    /// to obtain signed time before a shifted sequence starts.
    pub fn time(self) -> Duration {
        Duration::from_secs_f64(self.seconds().max(0.))
    }

    pub fn seconds(self) -> f64 {
        self.exact() / self.fps
    }

    pub fn progress(self) -> f64 {
        if self.count <= 1 {
            return 1.;
        }
        (self.exact() / (self.count - 1) as f64).clamp(0., 1.)
    }

    pub fn frames(self, duration: Duration) -> i64 {
        (duration.as_secs_f64() * self.fps).round() as i64
    }

    pub fn shift(self, from: i64, count: i64) -> (Self, bool) {
        let count = if count <= 0 {
            if from < 0 {
                self.count.saturating_add(from.unsigned_abs())
            } else {
                self.count.saturating_sub(from as u64)
            }
        } else {
            count as u64
        };
        let shifted = Self {
            index: self.index.saturating_sub(from),
            count,
            ..self
        };
        let visible = shifted.index >= 0 && (shifted.index as u64) < count;
        (shifted, visible)
    }

    pub fn looped(self, count: u64) -> Self {
        assert!(count > 0, "render frame loop needs a positive count");
        let count_i64 = i64::try_from(count).expect("frame count exceeds i64");
        let mut index = self.index.rem_euclid(count_i64);
        if index == 0 && self.subframe < 0. && self.index != 0 {
            index = count_i64;
        }
        Self {
            index,
            count,
            ..self
        }
    }

    #[track_caller]
    pub fn sequence(
        self,
        ui: &mut UiContext<'_>,
        from: i64,
        count: i64,
        view: impl FnOnce(&mut UiContext<'_>, Frame),
    ) {
        let (frame, visible) = self.shift(from, count);
        let caller = std::panic::Location::caller();
        let mut key = plico::macro_support::StableHasher::new();
        key.write(b"plico-render.sequence");
        key.write(caller.file().as_bytes());
        key.write_u64(u64::from(caller.line()));
        key.write_u64(u64::from(caller.column()));
        ui.keyed(key.finish(), |ui| {
            let _ = layer(ui)
                + |ui| {
                    if visible {
                        view(ui, frame);
                    }
                };
        });
    }

    pub fn interpolate(self, input: &[f64], output: &[f64]) -> f64 {
        interpolate(self.exact(), input, output, Interpolation::default())
    }

    pub fn interpolate_with(
        self,
        input: &[f64],
        output: &[f64],
        options: Interpolation<impl Curve>,
    ) -> f64 {
        interpolate(self.exact(), input, output, options)
    }

    /// Interpolate colors on this frame, resolving tokens through the view's theme.
    pub fn interpolate_color(self, theme: Theme, input: &[f64], output: &[Color]) -> Color {
        interpolate_color(theme, self.exact(), input, output, Interpolation::default())
    }

    pub fn spring(self, options: SpringOptions) -> f64 {
        options.progress(self.time())
    }

    pub fn spring_in(self, options: SpringOptions, frames: u64) -> f64 {
        if frames == 0 {
            return 1.;
        }
        let elapsed = options
            .settle_time()
            .mul_f64(self.exact().max(0.) / frames as f64);
        options.progress(elapsed)
    }
}

/// A full-size composition layer stacked above earlier siblings.
#[track_caller]
pub fn layer<'u, 'e>(ui: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    column(ui).position(Position::Absolute).inset(0.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Extrapolate;

    #[test]
    fn time_shift_loop_and_progress_follow_frame_position() {
        let frame = Frame::new(15, 31, 30.);
        assert_eq!(frame.time(), Duration::from_millis(500));
        assert_eq!(frame.progress(), 0.5);
        assert_eq!(frame.shift(10, 10).0.index, 5);
        assert!(frame.shift(10, 10).1);
        assert_eq!(Frame::new(-1, 30, 30.).looped(10).index, 9);
    }

    #[test]
    fn fractional_samples_preserve_the_composition_and_sequence_indices() {
        let frame = Frame::sampled(8, 20, 4., -0.25);
        let looping = frame.looped(4);
        assert_eq!(looping.index, 4);
        assert_eq!(looping.exact(), 3.75);
        assert_eq!(frame.shift(8, 4).0.exact(), -0.25);
        assert!(frame.shift(8, 4).1);
        let pre = Frame::sampled(0, 20, 4., -0.25).looped(4);
        assert_eq!(pre.index, 0);
        assert_eq!(pre.seconds(), -0.0625);
        assert_eq!(pre.progress(), 0.);
        assert_eq!(frame.interpolate(&[0., 10.], &[0., 100.]), 77.5);
    }

    #[test]
    fn interpolation_clamps_extends_and_eases_each_segment() {
        let input = [0., 10., 20.];
        let output = [0., 100., 50.];
        assert_eq!(
            interpolate(-1., &input, &output, Interpolation::default()),
            0.
        );
        assert_eq!(
            interpolate(15., &input, &output, Interpolation::default()),
            75.
        );
        assert_eq!(
            interpolate(
                30.,
                &input,
                &output,
                Interpolation {
                    right: Extrapolate::Extend,
                    ..Interpolation::default()
                }
            ),
            0.
        );
        assert!(Frame::new(8, 30, 30.).spring(SpringOptions::BOUNCY) > 0.);
    }
}
