use kurbo::{Affine, Vec2};

use crate::{Point, Size};

/// Positive uniform scaling about the node's center and translation in
/// logical pixels. Layout keeps using the node's untransformed size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presentation {
    translation: [f32; 2],
    scale: f32,
}

impl Default for Presentation {
    fn default() -> Self {
        Self {
            translation: [0.; 2],
            scale: 1.,
        }
    }
}

impl Presentation {
    pub fn translated(mut self, x: f32, y: f32) -> Self {
        if x.is_finite() && y.is_finite() {
            self.translation = [x, y];
        }
        self
    }

    pub fn scaled(mut self, scale: f32) -> Self {
        if scale.is_finite() && scale > 0. {
            self.scale = scale;
        }
        self
    }

    pub(crate) fn placement(self, origin: Point, size: Size) -> Affine {
        let [x, y] = self.translation;
        let offset = Vec2::new(
            f64::from(origin.x) + f64::from(x),
            f64::from(origin.y) + f64::from(y),
        );
        if self.scale == 1. {
            return Affine::translate(offset);
        }
        let scale = f64::from(self.scale);
        let center =
            Vec2::new(f64::from(size.width), f64::from(size.height)) * (0.5 * (1. - scale));
        Affine::translate(offset + center) * Affine::scale(scale)
    }
}
