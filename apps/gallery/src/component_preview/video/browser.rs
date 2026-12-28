use plico::Bitmap;
use plico_tree::prelude::*;
use plico_video::{BrowserVideoError, BrowserVideoPlayer, seek_bar};

struct Video {
    player: BrowserVideoPlayer,
    shown: bool,
    frame: Option<Bitmap>,
}

#[rustfmt::skip]
pub(in crate::component_preview) fn preview(ui: &mut Ui<'_>) {
    ui.local_async(
        |wake| {
            let player = BrowserVideoPlayer::from_bytes(
                include_bytes!("../../../../../crates/plico-video/web/rgb.webm"),
                "video/webm",
                move || wake.request(),
            )?;
            player.set_loop(true);
            player.play();
            Ok::<_, BrowserVideoError>(Video {
                player,
                shown: true,
                frame: None,
            })
        },
        |video, ui| {
            let video = match video {
                Ok(video) => video,
                Err(error) => {
                    fmt!("{error}").show(ui);
                    return;
                }
            };
            let player = &video.player;
            player.set_presentation(video.shown && !ui.window_occluded(), ui.reduced_motion());
            let frame_error = match player.take_frame() {
                Ok(Some(frame)) => {
                    video.frame = Some(frame);
                    None
                }
                Ok(None) => None,
                Err(error) => Some(error.to_string()),
            };
            column().width_full().max_width(px(320.)).gap(8.).show(ui, |ui| {
                if video.shown {
                    super::picture(ui, video.frame.as_ref());
                }
                if let Some(error) = frame_error.or_else(|| player.error()) {
                    text(error).show(ui);
                }
                if let Some(at) = seek_bar("Playback position", player.position(), player.duration(),
                    Duration::from_millis(50)).show(ui)
                {
                    let _ = player.seek(at);
                }
                control_row(8.).show(ui, |ui| {
                    button(if player.wants_playback() { "Pause" } else { "Play" }).on_click(|| {
                        if player.wants_playback() {
                            player.pause();
                        } else {
                            player.play();
                        }
                    }).show(ui);
                    let mut muted = player.muted();
                    if switch("Mute", &mut muted).show(ui).changed() {
                        player.set_muted(muted);
                    }
                    if switch("Show video", &mut video.shown).show(ui).changed() {
                        ui.request_rebuild();
                    }
                });
            });
        },
    );
}
