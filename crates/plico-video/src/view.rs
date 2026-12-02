//! Declarative video view corresponding to MyGO ui/video.go::coreVideo.
use crate::FramePlayer;
use plico::{Bitmap, Image, UiContext, widgets::bitmap};
use std::cell::Cell;

/// Present the current frame and wake at its next deadline. The returned image
/// accepts the same sizing, fit, clipping and accessibility options as a bitmap.
/// Show a given player in one view at a time.
#[track_caller]
pub fn video<'u, 'e>(cx: &'u mut UiContext<'e>, player: &mut FramePlayer<Bitmap>) -> Image<'u, 'e> {
    let now = cx.now();
    let reduced = cx.display_preferences().reduce_motion;
    // A remounted view may retain an application-owned player; the time it
    // spent offscreen is not elapsed playback time.
    if !cx.state(|| Cell::new(false)).read().replace(true) {
        player.advance(now, false, reduced);
    }
    if let Some(due) = player.advance(now, !cx.window_occluded(), reduced) {
        cx.request_rebuild_at(due);
    }
    bitmap(cx, player.image())
}
