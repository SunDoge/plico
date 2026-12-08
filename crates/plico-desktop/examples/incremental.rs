//! Sparse animation work counters with an injected clock; no window or sleeps.
use plico::{Animation, Easing, VirtualClock};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::{TreeSource, TreeView, prelude::*};
use std::time::Duration;
struct Demo {
    labels: Vec<String>,
    changed: bool,
    layout: bool,
    calls: usize,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        let animation = Animation::tween(Duration::from_millis(200), Easing::EaseInOut);
        column().show(ui, |ui| {
            for (id, label) in self.labels.iter().enumerate() {
                let width = if id == 0 && self.layout && self.changed {
                    300.
                } else {
                    100.
                };
                let opacity = if id == 0 && !self.layout && self.changed {
                    0.2
                } else {
                    1.
                };
                let row = row()
                    .key(id)
                    .width(width)
                    .height(24.)
                    .shrink(0.)
                    .opacity(opacity);
                let row = if id == 0 {
                    row.animate_style(animation)
                } else {
                    row
                };
                row.show(ui, |ui| {
                    text(label.as_str()).show(ui);
                });
            }
        });
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut frames = Vec::new();
    for layout in [false, true] {
        let clock = VirtualClock::default();
        let mut text = TextContext::new();
        let mut source = TreeSource::with_clock(
            Demo {
                labels: (0..1000).map(|id| format!("Row {id}")).collect(),
                changed: false,
                layout,
                calls: 0,
            },
            clock.clone(),
        );
        let mut scene = Scene::new();
        let mut previous_calls = 0;
        for phase in ["cold", "idle", "retarget", "half", "end", "settled"] {
            if phase == "retarget" {
                source.update(|view| view.changed = true);
            }
            if matches!(phase, "half" | "end") {
                clock.advance(Duration::from_millis(100))?;
            }
            let (nodes, build_ms, scene_ms) =
                source.render_frame(&mut scene, &mut text, (800, 30000), 1.)?;
            let layout_runs = source.tree.last_layout_runs();
            let paint_runs = source.tree.last_paint_runs();
            let app_calls = source.view().calls;
            if matches!(phase, "half" | "end") {
                assert_eq!(app_calls, previous_calls);
                assert_eq!(layout_runs > 0, layout);
                assert!(paint_runs > 0);
            }
            if matches!(phase, "idle" | "settled") {
                assert_eq!(app_calls, previous_calls);
                assert_eq!((layout_runs, paint_runs), (0, 0));
            }
            frames.push(serde_json::json!({
                "mode": if layout { "layout" } else { "paint" },
                "phase": phase,
                "nodes": nodes,
                "build_us": build_ms * 1000.,
                "scene_us": scene_ms * 1000.,
                "app_calls": app_calls,
                "layout_runs": layout_runs,
                "paint_runs": paint_runs,
                "has_animation": source.has_anim(),
            }));
            previous_calls = app_calls;
        }
        assert!(!source.has_anim());
    }
    let directory =
        std::env::var("PLICO_REPORT_DIR").unwrap_or_else(|_| "reports/incremental".into());
    std::fs::create_dir_all(&directory)?;
    std::fs::write(
        format!("{directory}/report.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"note":"1000 rows with one active animation. Local CPU samples from retained declaration, layout, and scene encoding.","frames":frames}),
        )?,
    )?;
    println!("wrote {directory}/report.json");
    Ok(())
}
