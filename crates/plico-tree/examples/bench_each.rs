//! cargo run --release -p plico-tree --features plico-text/system --example bench_each
use plico_renderer::{Point, Scene, TextContext, UiEvent, testing::draw_frame};
use plico_tree::prelude::*;
use std::time::Instant;

#[derive(Debug, Clone, Copy)]
enum Mode {
    Full,
    Virtual,
    Fixed,
    Measured,
    Grid,
}
struct List {
    rows: Vec<(usize, String)>,
    mode: Mode,
}

#[component]
fn order(ui: &mut Ui<'_>, item: &(usize, String)) {
    control_row(12.).size(FULL, 52.).show(ui, |ui| {
        text(item.1.as_str()).grow(1.).show(ui);
        text("Tokyo").show(ui);
        text("Paid").show(ui);
        button("Open").show(ui);
    });
}

impl TreeView for List {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        match self.mode {
            Mode::Full => {
                scroll().size_full().show(ui, |ui| {
                    for item in &self.rows {
                        column().key(item.0).size(FULL, 52.).show(ui, |ui| order(ui, item));
                    }
                });
            }
            Mode::Virtual => {
                each(0..self.rows.len()).item_height(52.).show(ui, |ui, i| order(ui, &self.rows[i]));
            }
            Mode::Grid => {
                virtual_grid_view(&self.rows, |item| item.0, |item| item.1.clone()).cell_size(120., 132.)
                    .height(648.).show(ui, |ui, item| {
                        column().size_full().gap(4.).center().show(ui, |ui| {
                            box_().size(52., 60.).radius(6.).background(Color::ControlHover).show(ui);
                            text(item.1.as_str()).ellipsis(true).show(ui);
                            text("4 KB").color(Color::Muted).show(ui);
                        });
                    });
            }
            Mode::Fixed | Mode::Measured => {
                let list = each(&self.rows).key(|item| item.0).when(matches!(self.mode, Mode::Fixed), |list| {
                    list.item_height(52.)
                });
                list.show(ui, order);
            }
        }
    }
}

fn main() {
    measure(
        &[
            Mode::Full,
            Mode::Virtual,
            Mode::Fixed,
            Mode::Measured,
            Mode::Grid,
        ],
        None,
    );
}

#[test]
#[ignore = "run with mise run test:ui-cpu on an idle release benchmark host"]
fn virtual_list_cpu_budget() {
    measure(
        &[Mode::Virtual, Mode::Fixed, Mode::Measured, Mode::Grid],
        Some(Duration::from_millis(4)),
    );
}

fn measure(modes: &[Mode], budget: Option<Duration>) {
    let mut text = TextContext::new();
    text.set_paragraph_engine(Box::new(plico_text::TextSystem::new().unwrap()));
    for &mode in modes {
        let mut samples = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let mut mounted = 0;
        let grid = matches!(mode, Mode::Grid);
        let initial = if grid { (1017, 648) } else { (1024, 720) };
        let distance = if grid { 560. } else { 32. };
        for run in 0..6 {
            let rows = (0..3000).map(|i| (i, format!("Order {i:04}"))).collect();
            let mut src = TreeSource::new(List { rows, mode });
            let mut scene = Scene::new();
            let start = Instant::now();
            mounted = draw_frame(&mut src, &mut scene, &mut text, initial, 1.).0;
            if run > 0 {
                samples[0].push(start.elapsed());
            }
            let mut size = initial;
            for step in 0..48 {
                // Cross the seven/eight-column boundary on every resize.
                size = if grid {
                    (1015 + (step % 2) * 2, 648)
                } else {
                    (1024 + step * 2, 720 + step)
                };
                let start = Instant::now();
                draw_frame(&mut src, &mut scene, &mut text, size, 1.);
                if run > 0 && step >= 8 {
                    samples[1].push(start.elapsed());
                }
            }
            for step in 0..96 {
                let start = Instant::now();
                src.dispatch(
                    &mut text,
                    UiEvent::scroll_pixels(
                        Point { x: 30., y: 30. },
                        [0., if step < 48 { distance } else { -distance }],
                    ),
                )
                .assert_handled();
                draw_frame(&mut src, &mut scene, &mut text, size, 1.);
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
                times.iter().sum::<Duration>().as_secs_f64() * 1000. / times.len() as f64,
                times[times.len() / 2].as_secs_f64() * 1000.,
                p95.as_secs_f64() * 1000.
            );
        }
        println!();
    }
}
