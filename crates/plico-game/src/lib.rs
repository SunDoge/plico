//! Fixed-step games, cameras and pixel-art presentation adapted from MyGO plugins/game at
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (licenses/MyGo-MIT.txt).
use plico::drawing::{Affine, Drawing, Point, Rect, Shape};

/// Put a raster canvas in a viewport, using a whole number of physical pixels
/// per source pixel. A viewport smaller than the canvas crops it at 1×.
pub fn integer_fit(size: [u32; 2], viewport: Rect, device_scale: f64) -> (Rect, u32) {
    let [w, h] = size;
    if w == 0 || h == 0 || !(device_scale.is_finite() && device_scale > 0.) {
        return (Rect::ZERO, 0);
    }
    let factor = ((viewport.width() * device_scale / f64::from(w))
        .min(viewport.height() * device_scale / f64::from(h)) as u32)
        .max(1);
    let width = f64::from(w) * f64::from(factor) / device_scale;
    let height = f64::from(h) * f64::from(factor) / device_scale;
    // MyGO rounds destination origins by adding a half pixel and truncating.
    let snap = |v: f64| (v * device_scale + 0.5).trunc() / device_scale;
    let x = snap(viewport.center().x - width / 2.);
    let y = snap(viewport.center().y - height / 2.);
    (Rect::new(x, y, x + width, y + height), factor)
}

/// The world position at the viewport's center, zoom, and clockwise camera
/// rotation in degrees. Zero zoom selects a scale of one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Camera {
    pub position: Point,
    pub zoom: f64,
    pub rotation: f64,
}

impl Camera {
    fn scale(self) -> f64 {
        if self.zoom == 0. { 1. } else { self.zoom }
    }

    /// World coordinates to drawing coordinates, before pixel snapping.
    pub fn transform(self, viewport: Rect) -> Affine {
        Affine::translate(viewport.center().to_vec2())
            * Affine::scale(self.scale())
            * Affine::rotate(-self.rotation.to_radians())
            * Affine::translate(-self.position.to_vec2())
    }

    /// Map a pointer position relative to the viewport's top-left into the world.
    pub fn to_world(self, viewport: Rect, local: Point) -> Point {
        self.transform(viewport).inverse() * (viewport.origin() + local.to_vec2())
    }

    /// Axis-aligned world bounds enclosing the rotated viewport.
    pub fn visible(self, viewport: Rect) -> Rect {
        self.transform(viewport)
            .inverse()
            .transform_rect_bbox(viewport)
    }

    /// Draw in world coordinates with a viewport clip. Axis-aligned camera
    /// translations snap to physical pixels to keep tiles sharp as the camera pans.
    pub fn draw(
        self,
        output: &mut Drawing,
        viewport: Rect,
        device_scale: f64,
        world: impl FnOnce(&mut Drawing),
    ) {
        let mut transform = self.transform(viewport);
        if self.rotation == 0. && device_scale.is_finite() && device_scale > 0. {
            let [a, b, c, d, x, y] = transform.as_coeffs();
            let snap = |v: f64| (v * device_scale).round() / device_scale;
            transform = Affine::new([a, b, c, d, snap(x), snap(y)]);
        }
        output.clip(viewport.to_path(0.1), |drawing| {
            drawing.transformed(transform, world)
        });
    }
}

mod input;
mod view;
pub use input::Input;
pub use view::{Game, GameClock, RATE};
