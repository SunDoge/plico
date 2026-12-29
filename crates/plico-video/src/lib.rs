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
pub use gst::*;

mod frames;
pub use frames::{
    DecodeContext, DecodeResult, FrameDecoder, FramePlayer, FramePlayerError, VideoFrame,
};

mod apng;
mod gif;
#[cfg(feature = "ui")]
mod view;
#[cfg(feature = "ui")]
pub use view::{seek_bar, video};

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod browser;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub use browser::{BrowserVideoError, BrowserVideoPlayer, BrowserVideoState};

mod playout;
pub use playout::LiveFrameQueue;
