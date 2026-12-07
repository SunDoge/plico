//! Declarative video view corresponding to MyGO ui/video.go::coreVideo.
use crate::FramePlayer;
use plico::Bitmap;
use plico_tree::{
    Ui,
    widgets::{BitmapView, bitmap},
};

/// Present the current frame and schedule the next one at the player's deadline.
/// Show a given player in one view at a time.
#[track_caller]
pub fn video<'a>(ui: &mut Ui<'_>, player: &'a mut FramePlayer<Bitmap>) -> BitmapView<'a> {
    let now = ui.now();
    let reduced = ui.display_preferences().reduce_motion;
    // An application-owned player may outlive its view. Resume from its previous
    // playhead rather than advancing it by the time spent unmounted.
    let first = ui.local(|| true, |first, _| std::mem::take(first));
    if first {
        player.advance(now, false, reduced);
    }
    if let Some(due) = player.advance(now, !ui.window_occluded(), reduced) {
        ui.request_rebuild_at(due);
    }
    bitmap(player.image())
}
