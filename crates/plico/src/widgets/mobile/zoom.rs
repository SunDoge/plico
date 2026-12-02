//! MyGO ui/mobile/zoom.go (MIT, 2b2ff53d).
use crate::{GestureInput, WidgetRole, prelude::*};

/// Target scale and translation in logical pixels, relative to the unzoomed content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomState {
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}

impl Default for ZoomState {
    fn default() -> Self {
        Self {
            scale: 1.,
            x: 0.,
            y: 0.,
        }
    }
}

impl ZoomState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn clamp_pan(&mut self, [width, height]: [f32; 2]) {
        let extent = (self.scale - 1.).max(0.) * 0.5;
        self.x = self.x.clamp(-width * extent, width * extent);
        self.y = self.y.clamp(-height * extent, height * extent);
    }
}

/// Scale limits and magnification used by a double tap. Positive uniform scaling
/// is available on every Plico renderer; arbitrary subtree rotation is pending.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomOptions {
    pub min: f32,
    pub max: f32,
    pub double_tap: f32,
}

impl Default for ZoomOptions {
    fn default() -> Self {
        Self {
            min: 1.,
            max: 4.,
            double_tap: 2.,
        }
    }
}

impl ZoomOptions {
    fn resolved(self) -> Self {
        let positive = |n: f32, fallback| if n.is_finite() && n > 0. { n } else { fallback };
        let min = positive(self.min, 1.);
        let max = positive(self.max, 4.).max(min);
        Self {
            min,
            max,
            double_tap: positive(self.double_tap, 2.).clamp(min, max),
        }
    }
}

/// Fill and clip the parent. Pinching keeps the touched point stationary;
/// scrolling pans while zoomed and a double tap toggles magnification.
#[component]
pub fn zoomable(
    cx: &mut UiContext,
    label: &str,
    state: &mut ZoomState,
    options: ZoomOptions,
    content: impl FnOnce(&mut UiContext),
) {
    let options = options.resolved();
    if !state.scale.is_finite() || state.scale <= 0. {
        state.scale = 1.;
    }
    state.scale = state.scale.clamp(options.min, options.max);
    let capture_scroll = state.scale > 1.;
    column(cx)
        .width_percent(100.)
        .height_percent(100.)
        .clip(true)
        .semantic_role(WidgetRole::Image)
        .semantic_label(label)
        .gesture_input(capture_scroll)
        .children(|cx| {
            let size = cx.layout_size();
            if let Some([w, h]) = size {
                for event in cx.take_gestures() {
                    match event {
                        GestureInput::Zoom {
                            point: [x, y],
                            scale,
                            ..
                        } => {
                            let next = (state.scale * scale).clamp(options.min, options.max);
                            let k = next / state.scale;
                            let (x, y) = (x - w / 2., y - h / 2.);
                            state.x = x - (x - state.x) * k;
                            state.y = y - (y - state.y) * k;
                            state.scale = next;
                        }
                        GestureInput::Pan { delta: [dx, dy] } if state.scale > 1. => {
                            state.x -= dx;
                            state.y -= dy;
                        }
                        GestureInput::DoubleTap { point: [x, y] } => {
                            if state.scale > options.min {
                                state.scale = options.min;
                                state.x = 0.;
                                state.y = 0.;
                            } else {
                                state.scale = options.double_tap;
                                state.x = (w / 2. - x) * (state.scale - 1.);
                                state.y = (h / 2. - y) * (state.scale - 1.);
                            }
                        }
                        GestureInput::Pan { .. } => {}
                    }
                    state.clamp_pan([w, h]);
                }
                state.clamp_pan([w, h]);
            }
            if capture_scroll != (state.scale > 1.) {
                cx.request_rebuild();
            }
            let scale = cx
                .animate_to("zoom scale", state.scale, Animation::SNAPPY)
                .max(f32::EPSILON);
            let x = cx.animate_to("zoom x", state.x, Animation::SNAPPY);
            let y = cx.animate_to("zoom y", state.y, Animation::SNAPPY);
            column(cx)
                .width_percent(100.)
                .height_percent(100.)
                .translate(x, y)
                .scale(scale, scale)
                .children(content);
        });
}
