#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod app {
    use plico::prelude::*;
    use plico_desktop::{HostView, SurfaceSource, WindowOptions};
    use plico_video::{GstreamerOptions, GstreamerPlayer};
    use std::{ffi::OsString, time::Duration};

    const SLOT: &str = "video";
    struct PlayerView {
        player: GstreamerPlayer,
        muted: bool,
    }

    impl HostView for PlayerView {
        #[component]
        #[rustfmt::skip]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            let player = &self.player;
            let state = player.snapshot();
            let [width, height] = cx.viewport_size();
            column(cx).width_percent(100.).height_percent(100.).padding(20).gap(12) + |cx| {
                column(cx).key(SLOT).width((width - 40.).max(1.)).height((height - 144.).max(1.))
                    .background(Color::Literal(0x101014)).radius(12.).clip(true).aria_label("Video") + |_cx|
                {};
                if let Some(duration) = state.duration.filter(|duration| state.seekable && !duration.is_zero()) {
                    let mut position = state.position.min(duration).as_secs_f64();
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
                row(cx).align(Align::Center).gap(12.) + |cx| {
                    if button(cx).text(if state.wants_playback { "Pause" } else { "Play" }).clicked() {
                        if state.wants_playback {
                            player.pause();
                        } else {
                            player.play();
                        }
                    }
                    if switch(cx, "Mute", &mut self.muted).changed() {
                        player.set_muted(self.muted);
                    }
                    text!(cx, "{:.2} s", state.position.as_secs_f64());
                    text!(cx, "{:?}", state.state);
                };
                if let Some(error) = &state.error {
                    text(cx, error);
                }
            };
        }
    }
    pub fn run(input: Option<OsString>) -> Result<(), Box<dyn std::error::Error>> {
        let options = GstreamerOptions {
            prefer_nv12: true,
            ..Default::default()
        };
        let player = match input {
            Some(input) => match input.to_str().filter(|input| input.contains("://")) {
                Some(uri) => GstreamerPlayer::open_url(uri, options, || {}),
                None => GstreamerPlayer::open_path(input, options, || {}),
            },
            None => {
                GstreamerPlayer::open_owned_bytes(include_bytes!("../web/rgb.webm"), options, || {})
            }
        }?;
        let surface = player
            .surface()
            .with_progress_interval(Duration::from_millis(100));
        plico_desktop::run_source(
            SurfaceSource::new(
                PlayerView {
                    player,
                    muted: options.muted,
                },
                surface,
                SLOT,
            ),
            WindowOptions::new()
                .title("Plico · GStreamer")
                .initial_inner_size(960, 640),
        )?;
        Ok(())
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::run(std::env::args_os().nth(1))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn main() {}
