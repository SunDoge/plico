use plico::Bitmap;
use plico_tree::prelude::*;
use plico_video::{BrowserVideoError, BrowserVideoPlayer};
use std::time::Duration;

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
                    text_fmt(format_args!("{error}")).show(ui);
                    return;
                }
            };
            let player = &video.player;
            player.set_presentation(video.shown && !ui.window_occluded(), ui.display_preferences().reduce_motion);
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
                if let Some(duration) = player.duration().filter(|duration| !duration.is_zero()) {
                    let mut position = player.position().min(duration).as_secs_f64();
                    if slider(
                        "Playback position",
                        &mut position,
                        0.0..=duration.as_secs_f64(),
                    ).width_full().step(0.05).retain_value_while_pressed().show(ui).changed()
                    {
                        let _ = player.seek(Duration::from_secs_f64(position));
                    }
                }
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    if button(if player.wants_playback() { "Pause" } else { "Play" }).show(ui).clicked() {
                        if player.wants_playback() {
                            player.pause();
                        } else {
                            player.play();
                        }
                        ui.request_rebuild();
                    }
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
