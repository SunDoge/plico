//! Work counters for clock-driven 2048 transforms; not a GPU benchmark.
use gallery::{
    Page,
    game2048::{Direction, Game},
    retained_gallery::RetainedGallery,
};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::TreeSource;
use std::time::Duration;
fn main() {
    let clock = plico::VirtualClock::default();
    let game = Game::from_cells([
        [2, 2, 4, 8],
        [4, 8, 16, 32],
        [8, 16, 64, 128],
        [0, 0, 256, 512],
    ]);
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Game2048);
    gallery.game2048 = game;
    let mut source = TreeSource::with_clock(gallery, clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (1120, 820), 1.)
        .unwrap();
    source.update(|view| assert!(view.game2048.move_dir(Direction::Left)));
    let mut samples = Vec::new();
    for ms in [0, 50, 150, 250, 400, 600, 1000] {
        clock.set(Duration::from_millis(ms)).unwrap();
        let (nodes, build_ms, paint_ms) = source
            .render_frame(&mut scene, &mut text, (1120, 820), 1.)
            .unwrap();
        let layout_runs = source.tree.last_layout_runs();
        if [50, 150, 250].contains(&ms) {
            assert_eq!(layout_runs, 0);
        }
        samples.push(serde_json::json!({
            "ms": ms, "nodes": nodes, "build_ms": build_ms, "paint_ms": paint_ms,
            "layout_runs": layout_runs, "paint_runs": source.tree.last_paint_runs(),
            "animating": source.has_anim(),
        }));
    }
    println!("{}", serde_json::to_string_pretty(&samples).unwrap());
}
