//! Declarative video view corresponding to MyGO ui/video.go::coreVideo.
use crate::FramePlayer;
use plico::Bitmap;
use plico_tree::{
    Component, Ui, component_view,
    widgets::{BitmapView, bitmap, slider},
};
use std::time::Duration;

/// Present the current frame and schedule the next one at the player's deadline.
/// Show a given player in one view at a time.
pub fn video<'a>(ui: &mut Ui<'_>, player: &'a mut FramePlayer<Bitmap>) -> BitmapView<'a> {
    let now = ui.now();
    let reduced = ui.reduced_motion();
    // An application-owned player may outlive its view. Resume from its previous
    // playhead rather than advancing it by the time spent unmounted.
    let first = ui.local_value(true, |first, _| std::mem::take(first));
    if first {
        player.advance(now, false, reduced);
    }
    if let Some(due) = player.advance(now, !ui.window_occluded(), reduced) {
        ui.request_rebuild_at(due);
    }
    bitmap(player.image())
}

/// A scrubber for asynchronously decoded video. Keeps the thumb at the pointer
/// during a drag, even while the decoder reports an older playback position.
/// Pass no duration for a live or unseekable stream to omit the control.
pub fn seek_bar(
    label: &str,
    position: Duration,
    duration: Option<Duration>,
    step: Duration,
) -> impl Component<Response = Option<Duration>> + '_ {
    component_view(move |ui| {
        let duration = duration.filter(|d| !d.is_zero())?;
        let mut seconds = position.min(duration).as_secs_f64();
        slider(label, &mut seconds, 0.0..=duration.as_secs_f64())
            .width_full()
            .step(step.as_secs_f64())
            .retain_value_while_pressed()
            .show(ui)
            .changed()
            .then(|| Duration::try_from_secs_f64(seconds).unwrap_or(duration))
    })
}
