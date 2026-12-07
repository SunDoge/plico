//! Preview a composed animation with the same frames produced by export.
//! Run with `cargo run -p plico-render --example composition_player`.
use plico::{Bitmap, SystemClock};
use plico_desktop::{WakeCallback, WindowOptions};
use plico_render::{Composition, new_player};
use plico_tree::prelude::*;
use plico_video::{FramePlayer, video};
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
impl TreeView for Preview {
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        *self.wake.lock().unwrap() = Some(wake);
    }
    fn poll_updates(&mut self) -> bool {
        self.ready.swap(false, Ordering::AcqRel)
    }
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().width_full().padding(16.).gap(10.).show(ui, |ui| {
            video(ui, &mut self.player).size(480., 200.).show(ui);
            let duration = self.player.duration().unwrap_or_default().as_secs_f64();
            let mut seconds = self.player.position(ui.now()).as_secs_f64();
            if duration > 0.
                && slider("Preview time", &mut seconds, 0.0..=duration).width(300.).retain_value_while_pressed()
                    .show(ui).changed()
            {
                self.player.seek(Duration::from_secs_f64(seconds));
                ui.request_rebuild();
            }
            row().gap(10.).show(ui, |ui| {
                if button(if self.player.playing() { "Pause" } else { "Play" }).show(ui).clicked() {
                    if self.player.playing() {
                        self.player.pause();
                    } else {
                        self.player.play();
                    }
                    ui.request_rebuild();
                }
                if button("Rewind").show(ui).clicked() {
                    self.player.seek(Duration::ZERO);
                    ui.request_rebuild();
                }
                if checkbox("Loop", &mut self.looping).show(ui).changed() {
                    self.player.set_loop(self.looping);
                    ui.request_rebuild();
                }
                text_fmt(format_args!("{seconds:.2} / {duration:.2} s")).show(ui);
            });
            if let Some(error) = self.player.error() {
                text(error.to_string()).show(ui);
            }
        });
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wake = Arc::new(Mutex::new(None::<WakeCallback>));
    let ready = Arc::new(AtomicBool::new(false));
    let (worker_wake, worker_ready) = (wake.clone(), ready.clone());
    let comp = Composition::new(480, 200, 120, |cx, frame| {
        use plico::drawing::{Rect, Shape};
        canvas(frame.progress(), |progress, _, drawing| {
            drawing.fill(
                Rect::new(0., 0., 480., 200.).to_path(0.1),
                Color::Literal(0x192033),
            );
            let x = 32. + progress * 416.;
            drawing.fill_rounded_rect(
                Rect::new(x - 16., 84., x + 16., 116.).to_rounded_rect(6.),
                Color::Literal(0xf5b875),
            );
            false
        })
        .size_full()
        .show(cx);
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
        TreeSource::with_clock(
            Preview {
                player,
                wake,
                ready,
                looping: false,
            },
            SystemClock::default(),
        ),
        WindowOptions::new()
            .title("Composition preview")
            .initial_inner_size(540, 320),
    )?;
    Ok(())
}
