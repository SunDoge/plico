use plico::prelude::*;
use plico_video::{GstreamerOptions, GstreamerPlayer, gstreamer_video};
use std::time::Duration;

#[component]
#[rustfmt::skip]
pub(in crate::component_preview_legacy) fn preview(cx: &mut UiContext<'_>) {
    let wake = cx.rebuild_handle();
    let autoplay = !cx.display_preferences().reduce_motion;
    let storage = cx.state(|| {
        GstreamerPlayer::open_owned_bytes(
            include_bytes!("../../../../../crates/plico-video/web/rgb.webm"),
            GstreamerOptions {
                autoplay,
                looping: true,
                audio_output: false,
                ..Default::default()
            },
            move || wake.request(),
        )
    });
    let storage = storage.read();
    let player = match &*storage {
        Ok(player) => player,
        Err(error) => {
            text!(cx, "{error}");
            return;
        }
    };
    let snapshot = player.snapshot();
    column(cx).width_percent(100.).max_width(px(320.)).gap(8.) + |cx| {
        gstreamer_video(cx, player).size(320., 180.).fit(ImageFit::Contain).radius(8.).aria_label("RGB film");
        if let Some(duration) = snapshot.duration.filter(|duration| snapshot.seekable && !duration.is_zero()) {
            let mut position = snapshot.position.min(duration).as_secs_f64();
            if slider(
                cx,
                "Playback position",
                &mut position,
                0.0..=duration.as_secs_f64(),
            ).width_percent(100.).step(0.01).retain_value_while_pressed().changed()
            {
                player.seek(Duration::from_secs_f64(position));
            }
        }
        row(cx).align(Align::Center).gap(10.) + |cx| {
            if button(cx).text(if snapshot.wants_playback { "Pause" } else { "Play" }).clicked() {
                if snapshot.wants_playback {
                    player.pause();
                } else {
                    player.play();
                }
            }
            let looping = cx.state(|| true);
            let mut value = looping.get();
            if switch(cx, "Loop", &mut value).changed() {
                looping.set(value);
                player.set_loop(value);
            }
            text!(cx, "{:.2} s", snapshot.position.as_secs_f64());
        };
        if let Some(error) = &snapshot.error {
            text(cx, error);
        }
    };
}
