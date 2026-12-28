#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod app {
    use plico_desktop::WindowOptions;
    use plico_tree::{fmt, prelude::*};
    use plico_video::{GstreamerOptions, GstreamerPlayer, GstreamerSurface, seek_bar};
    use std::{cell::RefCell, ffi::OsString, rc::Rc, time::Duration};

    struct PlayerView {
        player: GstreamerPlayer,
        surface: Rc<RefCell<GstreamerSurface>>,
        muted: bool,
        start_on_mount: bool,
    }

    impl TreeView for PlayerView {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            // Show the preroll before starting playback. The first GPU frame
            // may take longer to submit than the start of a short clip.
            if self.start_on_mount && !ui.window_occluded() {
                let mounted = ui.local_value(ui.now(), |time, _| *time);
                if ui.now() == mounted {
                    ui.request_animation_frame();
                } else {
                    self.start_on_mount = false;
                    self.player.play();
                }
            }
            let player = &self.player;
            let state = player.snapshot();
            let [_, height] = ui.viewport_size();
            column().size_full().padding(20.).gap(12.).show(ui, |ui| {
                hosted(&self.surface).size(FULL, (height - 144.).max(1.)).background(Color::Literal(0x101014))
                    .radius(12.).clip(true).aria_label("Video").show(ui);
                let duration = state.duration.filter(|_| state.seekable);
                if let Some(at) = seek_bar(
                    "Playback position",
                    state.position,
                    duration,
                    Duration::from_millis(10),
                ).show(ui)
                {
                    player.seek(at);
                }
                control_row(12.).show(ui, |ui| {
                    button(if state.wants_playback { "Pause" } else { "Play" })
                        .on_click(|| player.set_playing(!state.wants_playback)).show(ui);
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
            autoplay: false,
            prefer_nv12: true,
            ..Default::default()
        };
        let player = match input {
            Some(input) => match input.to_str().filter(|input| input.contains("://")) {
                Some(uri) => GstreamerPlayer::open_url(uri, options, || {}),
                None => GstreamerPlayer::open_path(input, options, || {}),
            },
            None => GstreamerPlayer::open_owned_bytes(
                include_bytes!("../crates/plico-video/web/rgb.webm"),
                options,
                || {},
            ),
        }?;
        let surface = player
            .surface()
            .with_progress_interval(Duration::from_millis(100));
        plico_desktop::run_tree_with_services(
            PlayerView {
                player,
                surface: Rc::new(RefCell::new(surface)),
                muted: options.muted,
                start_on_mount: true,
            },
            WindowOptions::titled("Plico · GStreamer", 960, 640),
            plico_desktop::DesktopServices::interactive().display_idle(),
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
