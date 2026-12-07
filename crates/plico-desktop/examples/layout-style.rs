//! Deterministic captures and layout measurements driven by a virtual clock.
use std::{path::Path, time::Duration};

use gallery::{Page, retained_gallery::RetainedGallery};
use plico::{Animation, Easing, VirtualClock};
use plico_renderer::{FrameSource, Scene, SemanticAction, SemanticRole, TextContext};
use plico_tree::prelude::*;
use serde_json::{Value, json};

const CAPTURE_SIZE: (u32, u32) = (920, 780);
const BATCH_SIZE: (u32, u32) = (920, 30_000);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory =
        std::env::var("PLICO_REPORT_DIR").unwrap_or_else(|_| "reports/layout-style".into());
    let directory = Path::new(&directory);
    std::fs::create_dir_all(directory)?;
    let report = json!({
        "note": "Virtual clock. CPU build and scene timings exclude offscreen wgpu rendering and PNG encoding.",
        "frames": capture_layout(directory)?,
    });
    std::fs::write(
        directory.join("report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    let batch = json!({
        "note": "Single CPU samples for simultaneous width tweens. Build timing covers declaration and layout. No GPU or present.",
        "frames": sample_batch()?,
    });
    std::fs::write(
        directory.join("batch.json"),
        serde_json::to_vec_pretty(&batch)?,
    )?;
    println!("wrote {}", directory.display());
    Ok(())
}

fn capture_layout(directory: &Path) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Layout);
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(gallery, clock.clone());
    let mut tcx = TextContext::new();
    let mut scene = Scene::new();
    source.set_semantics_enabled(true);
    source.render_frame(&mut scene, &mut tcx, CAPTURE_SIZE, 1.)?;
    let target = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Animate layout", None)
        .expect("retained layout animation control")
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    source.set_semantics_enabled(false);

    let mut previous_ms = 0;
    let mut report = Vec::new();
    for ms in [0, 70, 140, 280, 4000] {
        clock.advance(Duration::from_millis(ms - previous_ms))?;
        previous_ms = ms;
        let (_, build_ms, scene_ms) =
            source.render_frame(&mut scene, &mut tcx, CAPTURE_SIZE, 1.)?;
        let path = directory.join(format!("{ms}.png"));
        plico_shell::renderer::render_to_png(
            &scene,
            CAPTURE_SIZE.0,
            CAPTURE_SIZE.1,
            source.base_color(),
            path.to_str()
                .ok_or("capture directory must be valid UTF-8")?,
        )?;
        report.push(json!({
            "time_ms": ms,
            "build_us": build_ms * 1000.,
            "scene_us": scene_ms * 1000.,
            "has_animation": source.has_anim(),
            "layout_runs": source.tree.last_layout_runs(),
            "paint_runs": source.tree.last_paint_runs(),
        }));
    }
    assert!(!source.has_anim(), "layout animation did not settle");
    Ok(report)
}

fn sample_batch() -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let mut batches = Vec::new();
    for count in [100, 1000] {
        let clock = VirtualClock::default();
        let mut source = TreeSource::with_clock(
            Batch {
                count,
                expanded: false,
                calls: 0,
            },
            clock.clone(),
        );
        let mut tcx = TextContext::new();
        let mut scene = Scene::new();
        source.render_frame(&mut scene, &mut tcx, BATCH_SIZE, 1.)?;
        source.update(|view| view.expanded = true);
        source.render_frame(&mut scene, &mut tcx, BATCH_SIZE, 1.)?;
        for ms in [100, 200, 300] {
            let previous_calls = source.view().calls;
            clock.advance(Duration::from_millis(100))?;
            let (_, build_ms, scene_ms) =
                source.render_frame(&mut scene, &mut tcx, BATCH_SIZE, 1.)?;
            let layouts = source.tree.last_layout_runs();
            assert_eq!(source.tree.last_created_nodes(), 0);
            if ms == 300 {
                assert_eq!(source.view().calls, previous_calls);
                assert_eq!(layouts, 0);
            } else {
                assert!(layouts > 0);
            }
            batches.push(json!({
                "animated_rows": count,
                "time_ms": ms,
                "build_us": build_ms * 1000.,
                "scene_us": scene_ms * 1000.,
                "app_calls": source.view().calls,
                "layout_runs": layouts,
                "has_animation": source.has_anim(),
            }));
        }
        assert!(!source.has_anim());
    }
    Ok(batches)
}

struct Batch {
    count: usize,
    expanded: bool,
    calls: usize,
}

impl TreeView for Batch {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        let target = if self.expanded { 200. } else { 100. };
        let animation = Animation::tween(Duration::from_millis(200), Easing::Linear);
        column().width_full().show(ui, |ui| {
            for id in 0..self.count {
                let width = ui.animate_to_keyed(id, target, animation);
                row()
                    .key(id)
                    .width(width)
                    .height(24.)
                    .shrink(0.)
                    .show(ui, |ui| {
                        text("Animated").show(ui);
                    });
            }
        });
    }
}
