//! Deterministic native-UI compositions rendered by Plico's wgpu backend.
//!
//! Frame and composition semantics are adapted from MyGO's MIT-licensed
//! `plugins/render`; see `SOURCES.md` and `licenses/mygo-MIT.txt`.

mod audio;
mod cancellation;
mod frame;
mod image_pattern;
mod images;
mod interpolate;
mod output;

pub use cancellation::Cancellation;
pub use frame::{Frame, layer};
pub use interpolate::{Curve, Extrapolate, Interpolation, interpolate, interpolate_color};
pub use output::{
    Codec, Composition, Encoder, Error, FrameOptions, MotionBlur, Progress, VideoOptions, frames,
    still, video,
};

pub use images::{ImageOptions, images, images_with_options};

pub use audio::AudioOptions;
pub use plico_audio::Sound;

#[cfg(not(target_arch = "wasm32"))]
pub use output::new_player;
