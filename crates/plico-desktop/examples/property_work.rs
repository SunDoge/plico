//! Native backend CPU probe; no window, GPU submission or present.
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::{TreeSource, TreeView, prelude::*};
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
enum Change {
    Color,
    Text,
    Size,
    Theme,
}
struct App {
    rows: usize,
    flip: bool,
    change: Change,
}
impl TreeView for App {
    fn theme(&self) -> plico::Theme {
        let mut theme = plico::Theme::default();
        if self.flip && matches!(self.change, Change::Theme) {
            theme.panel = 0x334455;
        }
        theme
    }
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().width(480.).height(360.).clip(true).show(ui, |ui| {
            for index in 0..self.rows {
                let active = index == 0 && self.flip;
                let fill = if active && matches!(self.change, Change::Color) {
                    Color::Accent
                } else {
                    Color::Panel
                };
                let width = if active && matches!(self.change, Change::Size) {
                    321.
                } else {
                    320.
                };
                let label = if active && matches!(self.change, Change::Text) {
                    "Value 0001"
                } else {
                    "Value 0000"
                };
                row()
                    .key(index)
                    .width(width)
                    .height(24.)
                    .shrink(0.)
                    .background(fill)
                    .show(ui, |ui| {
                        text(label).show(ui);
                    });
            }
        });
    }
}
fn main() {
    println!("rows,change,total_us,build_us,scene_us,layout_runs,paint_runs");
    for rows in [32, 256, 1024] {
        for change in [Change::Color, Change::Text, Change::Size, Change::Theme] {
            let mut source = TreeSource::with_clock(
                App {
                    rows,
                    flip: false,
                    change,
                },
                plico::VirtualClock::default(),
            );
            let mut text = TextContext::new();
            let mut scene = Scene::new();
            source
                .render_frame(&mut scene, &mut text, (480, 360), 1.)
                .unwrap();
            let mut total = [0.; 5];
            for index in 0..50 {
                source.update(|view| view.flip = !view.flip);
                let start = Instant::now();
                let (_, build_ms, scene_ms) = source
                    .render_frame(&mut scene, &mut text, (480, 360), 1.)
                    .unwrap();
                let elapsed_us = start.elapsed().as_secs_f64() * 1e6;
                let layout_runs = source.tree.last_layout_runs();
                assert_eq!(source.tree.last_created_nodes(), 0);
                if matches!(change, Change::Theme) {
                    assert_eq!(layout_runs, 0);
                }
                if index >= 10 {
                    for (sum, value) in total.iter_mut().zip([
                        elapsed_us,
                        build_ms * 1e3,
                        scene_ms * 1e3,
                        layout_runs as f64,
                        source.tree.last_paint_runs() as f64,
                    ]) {
                        *sum += value;
                    }
                }
            }
            let [total, build, scene, layouts, paints] = total.map(|sum| sum / 40.);
            println!("{rows},{change:?},{total:.2},{build:.2},{scene:.2},{layouts:.2},{paints:.2}");
        }
    }
}
