use plico_tree::prelude::*;
use plico_video::{GstreamerOptions, GstreamerPlayer};
use std::time::Duration;

#[plico_tree::component]
#[rustfmt::skip]
pub(in crate::component_preview) fn preview(ui: &mut Ui<'_>) {
    let autoplay = !ui.display_preferences().reduce_motion;
    ui.local_async(
        |wake| {
            let options = GstreamerOptions {
                autoplay,
                looping: true,
                audio_output: false,
                ..Default::default()
            };
            let player = GstreamerPlayer::open_owned_bytes(
                include_bytes!("../../../../../crates/plico-video/web/rgb.webm"), options, move || wake.request())?;
            Ok::<_, plico_video::GstreamerError>((player, options.looping))
        },
        |result, ui| {
            let (player, looping) = match result {
                Ok(state) => state,
                Err(error) => {
                    text_fmt(format_args!("{error}")).show(ui);
                    return;
                }
            };
            let snapshot = player.snapshot();
            column().width_full().max_width(px(320.)).gap(8.).show(ui, |ui| {
                super::picture(ui, snapshot.frame.as_ref().map(|frame| &frame.image));
                if let Some(duration) = snapshot.duration
                    .filter(|duration| snapshot.seekable && !duration.is_zero())
                {
                    let mut position = snapshot.position.min(duration).as_secs_f64();
                    if slider(
                        "Playback position",
                        &mut position,
                        0.0..=duration.as_secs_f64(),
                    ).width_full().step(0.01).retain_value_while_pressed().show(ui).changed()
                    {
                        player.seek(Duration::from_secs_f64(position));
                    }
                }
                row().align(Align::Center).gap(10.).show(ui, |ui| {
                    if button(if snapshot.wants_playback { "Pause" } else { "Play" }).show(ui).clicked() {
                        if snapshot.wants_playback {
                            player.pause();
                        } else {
                            player.play();
                        }
                    }
                    if switch("Loop", looping).show(ui).changed() {
                        player.set_loop(*looping);
                    }
                    text_fmt(format_args!("{:.2} s", snapshot.position.as_secs_f64())).show(ui);
                });
                if let Some(error) = snapshot.error {
                    text(error).show(ui);
                }
            });
        },
    );
}
