//! Play, pause and scrub a looping video.
//! @family Content
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use plico::prelude::*;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use plico_video::{BrowserVideoPlayer, BrowserVideoState, browser_video};
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use std::time::Duration;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let player = cx.state(|| {
        BrowserVideoPlayer::open(
            include_bytes!("../../../../crates/plico-video/web/rgb.webm"),
            "video/webm",
        ).inspect(|player| player.set_loop(true))
    });
    let player = player.read();
    let player = match &*player {
        Ok(player) => player,
        Err(error) => {
            text!(cx, "{error}");
            return;
        }
    };
    let show = cx.state(|| true);
    column(cx).width_percent(100.).max_width(px(320.)).gap(8.) + |cx| {
        if show.get() {
            browser_video(cx, player).size(320., 180.).fit(ImageFit::Contain).radius(8.).aria_label("RGB film");
        }
        if player.state() == BrowserVideoState::Failed {
            text(cx, player.error().as_deref().unwrap_or("Could not play this video."));
        }
        let duration = player.duration().unwrap_or_default().as_secs_f64();
        let mut position = player.position().as_secs_f64();
        if duration > 0.
            && slider(cx, "Playback position", &mut position, 0.0..=duration).width_percent(100.).step(0.05)
                .retain_value_while_pressed().changed()
        {
            let _ = player.seek(Duration::from_secs_f64(position));
        }
        row(cx).gap(8.).align(Align::Center) + |cx| {
            if button(cx).text(if player.wants_playback() { "Pause" } else { "Play" }).clicked() {
                if player.wants_playback() {
                    player.pause();
                } else {
                    player.play();
                }
                cx.request_rebuild();
            }
            let mut muted = player.muted();
            if switch(cx, "Mute", &mut muted).changed() {
                player.set_muted(muted);
            }
            let mut shown = show.get();
            if switch(cx, "Show video", &mut shown).changed() {
                show.set(shown);
            }
        };
    };
}

#[cfg(all(
    feature = "gstreamer",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
#[path = "video/gstreamer.rs"]
mod gstreamer;
#[cfg(all(
    feature = "gstreamer",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub(super) use gstreamer::preview;

#[cfg(not(any(
    all(target_arch = "wasm32", target_os = "unknown"),
    all(
        feature = "gstreamer",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    )
)))]
#[path = "video/frames.rs"]
mod frames;
#[cfg(not(any(
    all(target_arch = "wasm32", target_os = "unknown"),
    all(
        feature = "gstreamer",
        any(target_os = "linux", target_os = "macos", target_os = "windows")
    )
)))]
pub(super) use frames::preview;
