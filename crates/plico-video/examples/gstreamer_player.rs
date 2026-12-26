#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod app {
    use plico_desktop::WindowOptions;
    use plico_tree::{fmt, prelude::*};
    use plico_video::{GstreamerOptions, GstreamerPlayer, GstreamerSurface};
    use std::{cell::RefCell, ffi::OsString, rc::Rc, time::Duration};

    struct PlayerView {
        player: GstreamerPlayer,
        surface: Rc<RefCell<GstreamerSurface>>,
        muted: bool,
    }

    impl TreeView for PlayerView {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let player = &self.player;
            let state = player.snapshot();
            let [_, height] = ui.viewport_size();
            column().size_full().padding(20.).gap(12.).show(ui, |ui| {
                hosted(&self.surface).width_full().height((height - 144.).max(1.)).background(Color::Literal(0x101014))
                    .radius(12.).clip(true).aria_label("Video").show(ui);
                if let Some(duration) = state.duration.filter(|duration| state.seekable && !duration.is_zero()) {
                    let mut position = state.position.min(duration).as_secs_f64();
                    if slider(
                        "Playback position",
                        &mut position,
                        0.0..=duration.as_secs_f64(),
                    ).width_full().step(0.01).retain_value_while_pressed().show(ui).changed()
                    {
                        player.seek(Duration::from_secs_f64(position));
                    }
                }
                row().align(Align::Center).gap(12.).show(ui, |ui| {
                    if button(if state.wants_playback { "Pause" } else { "Play" }).show(ui).clicked() {
                        if state.wants_playback {
                            player.pause();
                        } else {
                            player.play();
                        }
                    }
                    if switch("Mute", &mut self.muted).show(ui).changed() {
                        player.set_muted(self.muted);
                    }
                    fmt!("{:.2} s", state.position.as_secs_f64()).show(ui);
                    fmt!("{:?}", state.state).show(ui);
                });
                if let Some(error) = &state.error {
                    text(error.as_str()).show(ui);
                }
            });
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
        plico_desktop::DesktopServices::interactive()
            .display_idle()
            .run_source(
                TreeSource::new(PlayerView {
                    player,
                    surface: Rc::new(RefCell::new(surface)),
                    muted: options.muted,
                }),
                WindowOptions::new()
                    .title("Plico · GStreamer")
                    .initial_inner_size(960, 640),
            )?;
        Ok(())
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    plico_desktop::with_external_gpu_queue(|| app::run(std::env::args_os().nth(1)))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn main() {}
