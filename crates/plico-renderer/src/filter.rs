//! Gaussian filters applied to isolated scene layers.

/// How a sampled image extends beyond its bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum BlurEdge {
    /// Transparent black.
    Transparent = 0,
    /// Repeat the closest edge pixel.
    Clamp = 1,
    /// Tile the image.
    Repeat = 2,
    /// Mirror each repeated tile.
    Mirror = 3,
}
/// An isotropic Gaussian blur in logical coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaussianBlur {
    /// Standard deviation in local coordinates.
    pub sigma: f32,
    /// Sampling outside the source image.
    pub edge: BlurEdge,
}
impl GaussianBlur {
    /// Blur with transparent pixels outside the source bounds.
    pub const fn new(sigma: f32) -> Self {
        Self {
            sigma,
            edge: BlurEdge::Transparent,
        }
    }

    /// Whether the logical sigma is supported before device scaling.
    pub fn is_valid(self) -> bool {
        self.sigma.is_finite() && (0. ..=64.).contains(&self.sigma)
    }
}
