//! Preview a composed animation with the same frames produced by export.
//! Run with `cargo run -p plico-render --example composition_player`.
use plico::prelude::*;
use plico_desktop::{HostView, Source, WakeCallback, WindowOptions};
use plico_render::{Composition, new_player};
use plico_video::FramePlayer;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

struct Preview {
    player: FramePlayer<Bitmap>,
    wake: Arc<Mutex<Option<WakeCallback>>>,
    ready: Arc<AtomicBool>,
    looping: bool,
}
impl HostView for Preview {
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        *self.wake.lock().unwrap() = Some(wake);
    }
    fn poll_updates(&mut self) -> bool {
        self.ready.swap(false, Ordering::AcqRel)
    }
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).width_percent(100.).padding(16).gap(10) + |cx| {
            plico_video::video(cx, &mut self.player).size(480., 200.);
            let duration = self.player.duration().unwrap_or_default().as_secs_f64();
            let mut seconds = self.player.position(cx.now()).as_secs_f64();
            if slider(cx, "Preview time", &mut seconds, 0.0..=duration).width(300.).changed() {
                self.player.seek(Duration::from_secs_f64(seconds));
            }
            row(cx).gap(10) + |cx| {
                if button(cx).text(if self.player.playing() { "Pause" } else { "Play" }).clicked() {
                    if self.player.playing() {
                        self.player.pause();
                    } else {
                        self.player.play();
                    }
                }
                if button(cx).text("Rewind").clicked() {
                    self.player.seek(Duration::ZERO);
                }
                if checkbox(cx, "Loop", &mut self.looping).changed() {
                    self.player.set_loop(self.looping);
                }
                text!(cx, "{seconds:.2} / {duration:.2} s");
            };
            if let Some(error) = self.player.error() {
                text(cx, error.to_string());
            }
        };
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wake = Arc::new(Mutex::new(None::<WakeCallback>));
    let ready = Arc::new(AtomicBool::new(false));
    let (worker_wake, worker_ready) = (wake.clone(), ready.clone());
    let comp = Composition::new(480, 200, 120, |cx, frame| {
        use plico::drawing::{Drawing, Rect, Shape};
        let mut drawing = Drawing::default();
        drawing.fill(
            Rect::new(0., 0., 480., 200.).to_path(0.1),
            Color::Literal(0x192033),
        );
        let x = 32. + frame.progress() * 416.;
        drawing.fill_rounded_rect(
            Rect::new(x - 16., 84., x + 16., 116.).to_rounded_rect(6.),
            Color::Literal(0xf5b875),
        );
        cx.draw(drawing);
    })
    .fps(30.);
    let player = new_player(comp, move || {
        worker_ready.store(true, Ordering::Release);
        let callback = worker_wake.lock().unwrap().clone();
        if let Some(f) = callback {
            f();
        }
    })?;
    plico_desktop::run_source(
        Source::new(Preview {
            player,
            wake,
            ready,
            looping: false,
        }),
        WindowOptions::new()
            .title("Composition preview")
            .initial_inner_size(540, 320),
    )?;
    Ok(())
}
