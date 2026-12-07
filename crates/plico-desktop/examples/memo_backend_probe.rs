//! Retained backend work with/without an application rebuild. CPU only.
use plico::VirtualClock;
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::{prelude::*, widgets::reveal};
use std::time::{Duration, Instant};
struct Demo {
    changed: bool,
    calls: usize,
    animate: bool,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        column().show(ui, |ui| {
            if self.animate {
                reveal()
                    .timing(Duration::ZERO, Duration::from_secs(10))
                    .show(ui, |ui| {
                        text("Retained paragraph")
                            .color(Color::Literal(0x222222))
                            .show(ui);
                    });
            }
            for index in usize::from(self.animate)..1000 {
                let color = if index == 0 && self.changed {
                    0xff0000
                } else {
                    0x222222
                };
                text("Retained paragraph")
                    .key(index)
                    .color(Color::Literal(color))
                    .show(ui);
            }
        });
    }
}

fn main() {
    println!(
        "mode,total_p50_us,total_p95_us,show_calls,layout_runs_per_frame,paint_runs_per_frame"
    );
    for mode in [
        "direct_unchanged",
        "forced_unchanged",
        "one_color_change",
        "host_reveal",
    ] {
        let clock = VirtualClock::default();
        let mut source = TreeSource::with_clock(
            Demo {
                changed: false,
                calls: 0,
                animate: mode == "host_reveal",
            },
            clock.clone(),
        );
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let mut samples = Vec::new();
        let mut layout_runs = 0;
        let mut paint_runs = 0;
        let mut first_glyph_transform = None;
        let mut before_calls = 0;
        for frame in 0..136 {
            if frame == 16 {
                before_calls = source.view().calls;
            }
            clock.advance(Duration::from_millis(16)).unwrap();
            if matches!(mode, "forced_unchanged" | "one_color_change") {
                source.update(|view| {
                    view.changed = mode == "one_color_change" && frame % 2 == 0;
                });
            }
            let start = Instant::now();
            source
                .render_frame(&mut scene, &mut text, (800, 600), 1.)
                .unwrap();
            let us = start.elapsed().as_secs_f64() * 1e6;
            if frame >= 16 {
                samples.push(us);
                layout_runs += source.tree.last_layout_runs();
                paint_runs += source.tree.last_paint_runs();
                if mode == "host_reveal" && (frame == 16 || frame == 135) {
                    let transform = scene
                        .flattened()
                        .commands
                        .into_iter()
                        .find_map(|command| match command {
                            plico_renderer::PaintCommand::GlyphRun { transform, .. } => {
                                Some(transform)
                            }
                            _ => None,
                        })
                        .expect("reveal paints its label");
                    if let Some(first) = first_glyph_transform {
                        assert_ne!(first, transform, "reveal must move between samples");
                    } else {
                        first_glyph_transform = Some(transform);
                    }
                }
            }
        }
        samples.sort_by(f64::total_cmp);
        let calls = source.view().calls - before_calls;
        assert_eq!(
            calls,
            if matches!(mode, "host_reveal" | "direct_unchanged") {
                0
            } else {
                120
            }
        );
        assert_eq!(layout_runs, 0);
        if matches!(mode, "direct_unchanged" | "forced_unchanged") {
            assert_eq!(paint_runs, 0);
        } else {
            assert!(paint_runs > 0);
        }
        println!(
            "{mode},{:.3},{:.3},{calls},{:.1},{:.1}",
            samples[60],
            samples[114],
            layout_runs as f64 / 120.,
            paint_runs as f64 / 120.,
        );
    }
}
