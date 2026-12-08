//! Compare immutable scene copies and retained and explicitly flattened frames without a window.
use plico::{Animation, Easing, VirtualClock};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::{TreeSource, TreeView, prelude::*};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
struct Demo {
    labels: Vec<String>,
    active: bool,
    layout: bool,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let progress = ui.animate_to(
            f32::from(self.active),
            Animation::tween(Duration::from_millis(200), Easing::EaseInOut),
        );
        column().show(ui, |ui| {
            for (id, label) in self.labels.iter().enumerate() {
                let width = if id == 0 && self.layout {
                    100. + (200. - 100.) * progress
                } else {
                    100.
                };
                let opacity = if id == 0 && !self.layout {
                    1. - 0.8 * progress
                } else {
                    1.
                };
                row()
                    .key(id)
                    .width(width)
                    .height(24.)
                    .shrink(0.)
                    .show(ui, |ui| {
                        text(label.as_str()).opacity(opacity).show(ui);
                    });
            }
        });
    }
}
fn median(samples: &mut [u128]) -> u128 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut results = Vec::new();
    let mut scene_copies = None;
    for mode in ["idle", "paint", "layout"] {
        for retained in [false, true] {
            let clock = VirtualClock::default();
            let mut tcx = TextContext::new();
            let mut source = TreeSource::with_clock(
                Demo {
                    labels: (0..1000).map(|i| format!("Row {i}")).collect(),
                    active: false,
                    layout: mode == "layout",
                },
                clock.clone(),
            );
            let mut scene = Scene::new();
            source
                .render_frame(&mut scene, &mut tcx, (800, 30000), 1.)
                .unwrap();
            if scene_copies.is_none() {
                let flattened = scene.flattened();
                let mut deep = Vec::new();
                let mut shared = Vec::new();
                for _ in 0..200 {
                    let start = Instant::now();
                    black_box(flattened.commands.to_vec());
                    deep.push(start.elapsed().as_nanos());
                    let start = Instant::now();
                    black_box(flattened.clone());
                    shared.push(start.elapsed().as_nanos());
                }
                scene_copies = Some(
                    serde_json::json!({"commands":flattened.commands.len(),"deep_copy_median_ns":median(&mut deep),"shared_snapshot_median_ns":median(&mut shared)}),
                );
            }
            if mode != "idle" {
                source.update(|view| view.active = true);
                source
                    .render_frame(&mut scene, &mut tcx, (800, 30000), 1.)
                    .unwrap();
            }
            let mut times = Vec::new();
            let mut layout_runs = 0;
            let mut paint_runs = 0;
            for _ in 0..80 {
                clock.advance(Duration::from_millis(1))?;
                let start = Instant::now();
                black_box(source.render_frame(&mut scene, &mut tcx, (800, 30000), 1.)?);
                if !retained {
                    black_box(scene.flattened());
                }
                times.push(start.elapsed().as_micros());
                layout_runs += source.tree.last_layout_runs();
                paint_runs += source.tree.last_paint_runs();
            }
            results.push(serde_json::json!({
                "scenario": mode,
                "path": if retained { "retained" } else { "flattened" },
                "frames": 80,
                "median_cpu_us": median(&mut times),
                "layout_runs": layout_runs,
                "paint_runs": paint_runs,
            }));
        }
    }
    let report = serde_json::json!({"note":"1000 text nodes; 80 virtual-clock frames per path, 200 scene copy samples. CPU only. Flattened timings include an explicit flat scene export after each retained frame.","scene_copy":scene_copies,"frames":results});
    std::fs::create_dir_all("reports/cache")?;
    std::fs::write(
        "reports/cache/report.json",
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{report}");
    Ok(())
}
