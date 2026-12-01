//! Experimental video playback. The default build does not link libmpv.
//! Enable `mpv` on desktop to use the software-frame reference backend.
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
mod view;
pub use view::video;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod browser;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub use browser::{BrowserVideoError, BrowserVideoPlayer, BrowserVideoState, browser_video};
