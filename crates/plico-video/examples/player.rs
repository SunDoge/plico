use plico_desktop::{EffectPayload, EffectQueue, EffectRequest, WindowOptions};
use plico_tree::{fmt, prelude::*};
use plico_video::{Player, VideoSurface};
use std::{cell::RefCell, rc::Rc, time::Duration};
struct Demo {
    player: Player,
    surface: Rc<RefCell<VideoSurface>>,
    paused: bool,
    status_key: (u64, bool, bool),
    started: Option<Duration>,
    close: bool,
    effects: EffectQueue,
    limit: Option<Duration>,
}
impl TreeView for Demo {
    fn poll_updates(&mut self) -> bool {
        let s = self.player.snapshot();
        let key = ((s.position * 10.) as u64, s.paused, s.error.is_some());
        let changed = key != self.status_key;
        self.status_key = key;
        changed
    }
    fn take_effect(&mut self) -> Option<EffectRequest> {
        if std::mem::take(&mut self.close) {
            self.effects
                .push(EffectPayload::window(plico_desktop::WindowCommand::Close));
        }
        self.effects.pop()
    }
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let status = self.player.snapshot();
        if let Some(limit) = self.limit {
            let now = ui.now();
            let deadline = self.started.get_or_insert(now).saturating_add(limit);
            if now >= deadline {
                self.close = true;
            } else {
                ui.request_rebuild_at(deadline);
            }
        }
        column().size_full().padding(20.).gap(12.).show(ui, |ui| {
            text("Plico × libmpv · software output").font_size(22.).show(ui);
            hosted(&self.surface).width_full().height(0.).grow(1.).min_height(180.).background(Color::Literal(0x101014))
                .radius(16.).clip(true).show(ui);
            row().gap(12.).show(ui, |ui| {
                if button(if self.paused { "Play" } else { "Pause" }).primary().show(ui).clicked() {
                    self.paused = !self.paused;
                    if let Err(e) = self.player.pause(self.paused) {
                        eprintln!("{e}");
                    }
                }
                if button("−10 s").show(ui).clicked()
                    && let Err(e) = self.player.seek(status.position - 10.)
                {
                    eprintln!("{e}");
                }
                if button("+10 s").show(ui).clicked()
                    && let Err(e) = self.player.seek(status.position + 10.)
                {
                    eprintln!("{e}");
                }
                fmt!(
                    "{:.1} / {:.1} s · {} frames",
                    status.position,
                    status.duration,
                    status.frames
                ).show(ui);
            });
            if let Some(error) = &status.error {
                text(error.as_str()).show(ui);
            }
        });
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // One positional input only; this experiment has no custom option parser.
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: player <file-or-url>")?;
    let player = Player::open(path, 1280, 720, false)?;
    let surface = player.surface();
    plico_desktop::DesktopServices::interactive()
        .display_idle()
        .run_source(
            TreeSource::with_clock(
                Demo {
                    player,
                    surface: Rc::new(RefCell::new(surface)),
                    paused: false,
                    status_key: (0, false, false),
                    started: None,
                    close: false,
                    effects: EffectQueue::default(),
                    limit: std::env::var("PLICO_VIDEO_PROBE_SECONDS")
                        .ok()
                        .and_then(|s| s.parse().ok())
                        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok()),
                },
                plico::SystemClock::default(),
            ),
            WindowOptions::new()
                .title("Plico video experiment")
                .initial_inner_size(1000, 700)
                .min_inner_size(640, 420),
        )?;
    Ok(())
}
