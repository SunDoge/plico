//! Network image presentation follows MyGO ui/netimage at 2b2ff53.
//! The host supplies image bytes and arrival times on the view's logical clock.

use crate::{Color, ImageAsset, ImageFit};
use std::time::Duration;

/// A ready image that arrived at a known time, or a fresh cache hit.
#[derive(Clone, Copy)]
pub struct NetImageSource<'a> {
    /// Encoded bitmap or self-contained SVG. SVG keeps its intrinsic size and
    /// uses the renderer’s restricted network parser.
    pub asset: &'a ImageAsset,
    /// Use the view clock for a new arrival. A fresh cache hit needs no transition.
    pub arrived_at: Option<Duration>,
}

/// The linear arrival transition shared by static and animated pictures.
pub const IMAGE_FADE_DURATION: Duration = Duration::from_millis(180);

/// Opacity of a picture that arrived `age` ago.
pub fn image_fade_opacity(age: Duration) -> f32 {
    (age.as_secs_f32() / IMAGE_FADE_DURATION.as_secs_f32()).min(1.)
}

/// Presentation and retained bitmap size for pictures supplied by a host.
#[derive(Clone, Copy, PartialEq)]
pub struct NetImageOptions {
    pub placeholder: Color,
    pub fit: ImageFit,
    /// Longest side of the retained bitmap, in pixels. Zero uses 2048.
    pub max_side: u32,
    pub no_fade: bool,
}

impl Default for NetImageOptions {
    fn default() -> Self {
        Self {
            placeholder: Color::Border,
            fit: ImageFit::Cover,
            max_side: 2048,
            no_fade: false,
        }
    }
}
