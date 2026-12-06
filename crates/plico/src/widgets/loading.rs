//! Loading indicators ported from MyGO plugins/loading at 2b2ff53d.
//! See licenses/MyGo-MIT.txt and licenses/Loading-dev-MIT.md.
use crate::{Color, UiContext, WidgetRole, drawing::Drawing, widgets::column};
use std::{cell::Cell, time::Duration};

mod catalog;
mod draw;
mod patterns;
mod radial;
mod shapes;
pub use catalog::LoadingKind;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    #[default]
    Linear,
    EaseInOut,
    Stacked,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    #[default]
    Round,
    Flat,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Sweep {
    #[default]
    Diagonal,
    Rows,
    Columns,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RippleDirection {
    #[default]
    Out,
    In,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WaveOrigin {
    #[default]
    Center,
    Bottom,
}

/// Size is measured in logical pixels. A zero size uses 20; a zero duration
/// uses the indicator's native cycle. Pausing holds the current pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadingOptions {
    pub size: f32,
    pub color: Color,
    pub duration: Duration,
    pub paused: bool,
    pub easing: Easing,
    pub cap: Cap,
    pub sweep: Sweep,
    pub direction: RippleDirection,
    pub origin: WaveOrigin,
}
impl Default for LoadingOptions {
    fn default() -> Self {
        Self {
            size: 20.,
            color: Color::Foreground,
            duration: Duration::ZERO,
            paused: false,
            easing: Easing::Linear,
            cap: Cap::Round,
            sweep: Sweep::Diagonal,
            direction: RippleDirection::Out,
            origin: WaveOrigin::Center,
        }
    }
}
impl LoadingOptions {
    /// Logical height after applying the default size.
    pub fn height(self) -> f32 {
        if self.size > 0. && self.size.is_finite() {
            self.size
        } else {
            20.
        }
    }
}

/// A loading indicator's elapsed time, with pause and resume continuity.
#[derive(Clone, Copy, PartialEq)]
pub struct LoadingClock {
    start: Duration,
    held: Option<Duration>,
}
impl LoadingClock {
    pub fn new(now: Duration) -> Self {
        Self {
            start: now,
            held: None,
        }
    }

    pub fn set_paused(&mut self, now: Duration, paused: bool) {
        match (self.held, paused) {
            (None, true) => self.held = Some(now.saturating_sub(self.start)),
            (Some(held), false) => {
                self.start = now.saturating_sub(held);
                self.held = None;
            }
            _ => {}
        }
    }

    pub fn elapsed(&self, now: Duration) -> Duration {
        self.held.unwrap_or_else(|| now.saturating_sub(self.start))
    }
}

/// Declare an indeterminate progress indicator with an accessible label.
#[track_caller]
pub fn loading_indicator(
    cx: &mut UiContext,
    kind: LoadingKind,
    label: &str,
    options: LoadingOptions,
) {
    let h = options.height();
    column(cx)
        .width(h * kind.aspect() as f32)
        .height(h)
        .shrink(0.)
        .semantic_role(WidgetRole::ProgressBar)
        .aria_label(label)
        .children(|cx| kind.paint(cx, options));
}
impl LoadingKind {
    /// Paint into the current layout container. The indicator keeps its
    /// aspect ratio and centers in the space allocated by the layout.
    #[track_caller]
    pub fn paint(self, cx: &mut UiContext, options: LoadingOptions) {
        let now = cx.now();
        let timer = cx.state(|| Cell::new(LoadingClock::new(now)));
        let timer = timer.read();
        let mut state = timer.get();
        state.set_paused(now, options.paused);
        let elapsed = state.elapsed(now);
        timer.set(state);
        let still = cx.display_preferences().reduce_motion;
        if !cx.presentation_visible() {
            return;
        }
        let h = options.height();
        let [w, h] = cx.layout_size().unwrap_or([h * self.aspect() as f32, h]);
        if !options.paused && !still {
            cx.draw_animated_into(move |now, drawing| {
                let elapsed = state.elapsed(now);
                self.draw_into(f64::from(w), f64::from(h), elapsed, false, options, drawing);
            });
        } else {
            cx.draw(self.drawing(f64::from(w), f64::from(h), elapsed, still, options));
        }
    }

    fn drawing(
        self,
        width: f64,
        height: f64,
        elapsed: Duration,
        still: bool,
        options: LoadingOptions,
    ) -> Drawing {
        let mut drawing = Drawing::default();
        self.draw_into(width, height, elapsed, still, options, &mut drawing);
        drawing
    }

    /// Append a sampled pose, centered in the supplied logical dimensions.
    pub fn draw_into(
        self,
        width: f64,
        height: f64,
        elapsed: Duration,
        still: bool,
        options: LoadingOptions,
        drawing: &mut Drawing,
    ) {
        let aspect = self.aspect();
        let s = height.min(width / aspect);
        if s <= 0. {
            return;
        }
        let period = if options.duration.is_zero() {
            self.cycle()
        } else {
            options.duration
        };
        let mut frame = draw::Frame {
            x: (width - s * aspect) * 0.5,
            y: (height - s) * 0.5,
            s,
            cycles: if still {
                0.
            } else {
                elapsed.as_secs_f64() / period.as_secs_f64()
            },
            still,
            options,
            color: options.color,
            paint: drawing,
        };
        self.render(&mut frame);
    }
}

#[cfg(test)]
mod tests;
