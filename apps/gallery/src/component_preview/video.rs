//! Play, pause and scrub a looping video.
//! @family Content

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
#[path = "video/browser.rs"]
mod backend;

#[cfg(all(
    feature = "gstreamer",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
#[path = "video/gstreamer.rs"]
mod backend;

#[cfg(not(any(
    all(target_arch = "wasm32", target_os = "unknown"),
    all(
        feature = "gstreamer",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    )
)))]
#[path = "video/frames.rs"]
mod backend;

pub(super) use backend::preview;

#[cfg(any(
    all(target_arch = "wasm32", target_os = "unknown"),
    all(
        feature = "gstreamer",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    )
))]
fn picture(ui: &mut plico_tree::Ui<'_>, frame: Option<&plico::Bitmap>) {
    use plico_tree::prelude::*;
    use std::sync::OnceLock;

    static POSTER: OnceLock<plico::Bitmap> = OnceLock::new();
    bitmap(frame.unwrap_or_else(|| {
        POSTER.get_or_init(|| plico::Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).unwrap())
    }))
    .size(320., 180.)
    .radius(8.)
    .aria_label("RGB film")
    .show(ui);
}
