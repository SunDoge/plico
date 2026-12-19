//! Video playback with optional desktop and browser media backends.
#[cfg(all(
    feature = "gstreamer",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
mod gst;
#[cfg(all(
    feature = "gstreamer",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub use gst::{
    GstreamerError, GstreamerFrame, GstreamerOptions, GstreamerPlayer, GstreamerSnapshot,
    GstreamerState,
};

#[cfg(all(
    feature = "gstreamer-wgpu",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub use gst::{GstreamerNv12Frame, GstreamerSurface};

#[cfg(all(feature = "mpv", not(target_arch = "wasm32")))]
mod memory_input;
#[cfg(all(feature = "mpv", not(target_arch = "wasm32")))]
mod mpv;
#[cfg(all(feature = "mpv", not(target_arch = "wasm32")))]
pub use mpv::*;

#[cfg(all(feature = "mpv-wgpu-gl", target_os = "linux"))]
mod gpu;
#[cfg(all(feature = "mpv-wgpu-gl", target_os = "linux"))]
pub use gpu::{GpuPlayer, GpuVideoSurface};

mod frames;
pub use frames::{
    DecodeContext, DecodeResult, FrameDecoder, FramePlayer, FramePlayerError, VideoFrame,
};

mod apng;
mod gif;
#[cfg(feature = "ui")]
mod view;
#[cfg(feature = "ui")]
pub use view::video;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod browser;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub use browser::{BrowserVideoError, BrowserVideoPlayer, BrowserVideoState};

mod playout;
pub use playout::LiveFrameQueue;
