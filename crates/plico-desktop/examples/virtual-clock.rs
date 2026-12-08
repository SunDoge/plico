//! External logical time drives retained UI frames without sleeping or opening a window.
use plico::{Clock, VirtualClock};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::prelude::*;
use std::time::Duration;

struct Timer;

impl TreeView for Timer {
    fn show(&mut self, ui: &mut Ui<'_>) {
        fmt!("{} ms", ui.now().as_millis()).show(ui);
        if ui.now() < Duration::from_millis(200) {
            ui.request_animation_frame();
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(Timer, clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source.set_semantics_enabled(true);
    for step in [0, 100, 0, 100] {
        clock.advance(Duration::from_millis(step))?;
        source.render_frame(&mut scene, &mut text, (640, 300), 1.)?;
        let snapshot = source.semantics();
        let labels: Vec<_> = snapshot
            .nodes
            .iter()
            .filter_map(|node| node.label.as_deref())
            .collect();
        println!(
            "{:?}: {labels:?}, next_frame={}",
            clock.now(),
            source.has_anim()
        );
    }
    assert!(!source.has_anim());
    Ok(())
}
