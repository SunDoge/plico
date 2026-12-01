//! Deterministic native-UI compositions rendered by Plico's wgpu backend.
//!
//! Frame and composition semantics are adapted from MyGO's MIT-licensed
//! `plugins/render`; see `SOURCES.md` and `licenses/mygo-MIT.txt`.

mod frame;
mod interpolate;
mod output;

pub use frame::{Frame, layer};
pub use interpolate::{Curve, Extrapolate, Interpolation, interpolate, interpolate_color};
pub use output::{
    Codec, Composition, Error, FrameOptions, MotionBlur, Progress, VideoOptions, frames, images,
    still, video,
};
