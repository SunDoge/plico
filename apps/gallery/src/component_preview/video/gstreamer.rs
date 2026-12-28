use plico_tree::prelude::*;
use plico_video::{GstreamerOptions, GstreamerPlayer, seek_bar};

#[plico_tree::component]
#[rustfmt::skip]
pub(in crate::component_preview) fn preview(ui: &mut Ui<'_>) {
    let autoplay = !ui.reduced_motion();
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
                    fmt!("{error}").show(ui);
                    return;
                }
            };
            let snapshot = player.snapshot();
            column().width_full().max_width(px(320.)).gap(8.).show(ui, |ui| {
                super::picture(ui, snapshot.frame.as_ref().map(|frame| &frame.image));
                let duration = snapshot.duration.filter(|_| snapshot.seekable);
                if let Some(at) = seek_bar("Playback position", snapshot.position, duration,
                    Duration::from_millis(10)).show(ui)
                {
                    player.seek(at);
                }
                control_row(10.).show(ui, |ui| {
                    button(if snapshot.wants_playback { "Pause" } else { "Play" })
                        .on_click(|| player.set_playing(!snapshot.wants_playback)).show(ui);
                    if switch("Loop", looping).show(ui).changed() {
                        player.set_loop(*looping);
                    }
                    fmt!("{:.2} s", snapshot.position.as_secs_f64()).show(ui);
                });
                if let Some(error) = snapshot.error {
                    text(error).show(ui);
                }
            });
        },
    );
}
