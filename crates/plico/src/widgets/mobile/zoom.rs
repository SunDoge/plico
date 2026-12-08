//! MyGO ui/mobile/zoom.go (MIT, 2b2ff53d).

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
