//! Real host animation work; virtual time excludes vsync and scheduling noise.
use gallery::{Page, retained_gallery::RetainedGallery};
use plico::VirtualClock;
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::TreeSource;
use std::time::{Duration, Instant};
fn main() {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    eprintln!("adapter: {:?}", renderer.adapter_info());
    let mut reports = vec![];
    for (columns, rows, mines) in [(16, 16, 40), (30, 16, 99), (64, 64, 800)] {
        let clock = VirtualClock::default();
        let mut gallery = RetainedGallery::default();
        gallery.shell.navigation.go(Page::Mines);
        gallery.mines.configure(columns, rows, mines);
        let mut source = TreeSource::with_clock(gallery, clock.clone());
        source.set_semantics_enabled(true);
        let mut text = TextContext::new();
        renderer.configure_text(&mut text, 1.).unwrap();
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (1120, 820), 1.)
            .unwrap();
        let label = format!("Row {}, column {}: hidden", rows / 2 + 1, columns / 2 + 1);
        let target = source
            .semantics()
            .node_by_role(plico_renderer::SemanticRole::Button, &label, None)
            .unwrap()
            .id;
        assert!(source.handle_semantic_action(plico_renderer::SemanticAction::Click { target }));
        source.set_semantics_enabled(false);
        let mut frames = vec![];
        for frame in 0..45 {
            clock.set(Duration::from_millis(frame * 17)).unwrap();
            let start = Instant::now();
            let (nodes, build_ms, paint_ms) = source
                .render_frame(&mut scene, &mut text, (1120, 820), 1.)
                .unwrap();
            let cpu_us = start.elapsed().as_micros();
            let gpu = Instant::now();
            renderer
                .render_scene(&scene, [1120, 820], [1.; 4], true)
                .unwrap();
            let gpu_us = gpu.elapsed().as_micros();
            let batch = format!("{:?}", renderer.batch_stats());
            frames.push(serde_json::json!({
                "frame": frame, "nodes": nodes, "us": cpu_us, "gpu_us": gpu_us,
                "batch": batch, "build_ms": build_ms, "paint_ms": paint_ms,
                "layout_runs": source.tree.last_layout_runs(),
                "paint_runs": source.tree.last_paint_runs(),
            }));
        }
        let mut timer = vec![];
        for ms in [2000, 2017, 2034, 2500, 3000] {
            clock.set(Duration::from_millis(ms)).unwrap();
            let (_, build_ms, paint_ms) = source
                .render_frame(&mut scene, &mut text, (1120, 820), 1.)
                .unwrap();
            timer.push(serde_json::json!({
                "ms": ms, "build_ms": build_ms, "paint_ms": paint_ms,
                "layout_runs": source.tree.last_layout_runs(),
                "paint_runs": source.tree.last_paint_runs(),
            }));
        }
        reports
            .push(serde_json::json!({"columns":columns,"rows":rows,"frames":frames,"timer":timer}));
    }
    println!("{}", serde_json::to_string_pretty(&reports).unwrap());
}
