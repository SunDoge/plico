//! cargo run --release -p plico-tree --features plico-text/system --example bench_each
use plico_renderer::{
    FrameSource, GesturePhase, Point, Scene, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::prelude::*;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
enum Mode {
    Full,
    Virtual,
    Fixed,
    Measured,
}
struct List {
    rows: Vec<(usize, String)>,
    mode: Mode,
}

#[component]
fn order(ui: &mut Ui<'_>, item: &(usize, String)) {
    row()
        .height(52.)
        .width_full()
        .align(Align::Center)
        .gap(12.)
        .show(ui, |ui| {
            text(item.1.as_str()).grow(1.).show(ui);
            text("Tokyo").show(ui);
            text("Paid").show(ui);
            button("Open").show(ui);
        });
}

impl TreeView for List {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        match self.mode {
            Mode::Full => {
                scroll().size_full().show(ui, |ui| {
                    for item in &self.rows {
                        column()
                            .key(item.0)
                            .width_full()
                            .height(52.)
                            .show(ui, |ui| order(ui, item));
                    }
                });
            }
            Mode::Virtual => {
                each(0..self.rows.len())
                    .item_height(52.)
                    .show(ui, |ui, i| order(ui, &self.rows[i]));
            }
            Mode::Fixed | Mode::Measured => {
                let list = each(&self.rows).key(|item| item.0);
                let list = if matches!(self.mode, Mode::Fixed) {
                    list.item_height(52.)
                } else {
                    list
                };
                list.show(ui, order);
            }
        }
    }
}

fn main() {
    measure(
        &[Mode::Full, Mode::Virtual, Mode::Fixed, Mode::Measured],
        None,
    );
}

#[test]
#[ignore = "run with bun run test:ui-cpu on an idle release benchmark host"]
fn virtual_list_cpu_budget() {
    measure(
        &[Mode::Virtual, Mode::Fixed, Mode::Measured],
        Some(Duration::from_millis(4)),
    );
}

fn measure(modes: &[Mode], budget: Option<Duration>) {
    let mut text = TextContext::new();
    text.set_paragraph_engine(Box::new(plico_text::TextSystem::new().unwrap()));
    for &mode in modes {
        let mut samples = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let mut mounted = 0;
        for run in 0..6 {
            let rows = (0..3000).map(|i| (i, format!("Order {i:04}"))).collect();
            let mut src = TreeSource::new(List { rows, mode });
            let mut scene = Scene::new();
            let start = Instant::now();
            mounted = src
                .render_frame(&mut scene, &mut text, (1024, 720), 1.)
                .unwrap()
                .0;
            if run > 0 {
                samples[0].push(start.elapsed());
            }
            for step in 0..48 {
                let start = Instant::now();
                src.render_frame(&mut scene, &mut text, (1024 + step * 2, 720 + step), 1.)
                    .unwrap();
                if run > 0 && step >= 8 {
                    samples[1].push(start.elapsed());
                }
            }
            for step in 0..96 {
                let start = Instant::now();
                assert!(
                    src.dispatch(
                        &mut text,
                        UiEvent::Wheel(WheelEvent {
                            position: Point { x: 30., y: 30. },
                            delta_y: if step < 48 { 32. } else { -32. },
                            delta_x: 0.,
                            delta_mode: WheelDeltaMode::Pixel,
                            phase: GesturePhase::Changed,
                            modifiers: Default::default()
                        })
                    )
                    .handled
                );
                src.render_frame(&mut scene, &mut text, (1118, 767), 1.)
                    .unwrap();
                if run > 0 && step % 48 >= 8 {
                    samples[2 + step / 48].push(start.elapsed());
                }
            }
        }
        print!("{mode:?} nodes={mounted}");
        for (name, mut times) in ["mount", "resize", "wheel", "reverse"]
            .into_iter()
            .zip(samples)
        {
            times.sort();
            let p95 = times[(times.len() * 95).div_ceil(100) - 1];
            if let Some(limit) = budget
                && name != "mount"
            {
                assert!(
                    p95 <= limit,
                    "{mode:?} {name} CPU p95 {p95:?} exceeds {limit:?}"
                );
            }
            print!(
                " {name} mean/median/p95 {:.4}/{:.4}/{:.4} ms",
                times.iter().sum::<std::time::Duration>().as_secs_f64() * 1000.
                    / times.len() as f64,
                times[times.len() / 2].as_secs_f64() * 1000.,
                p95.as_secs_f64() * 1000.
            );
        }
        println!();
    }
}
