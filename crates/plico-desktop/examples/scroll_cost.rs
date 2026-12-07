//! Run with cargo run --release -p plico-desktop --example scroll_cost.
use plico_renderer::{
    FrameSource, GesturePhase, Point, Scene, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::prelude::*;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
enum List {
    Plain,
    Fixed,
    Variable,
}

struct Rows {
    count: usize,
    list: List,
    peak_row_builds: usize,
}

impl TreeView for Rows {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let mut built = 0;
        let sample = |ui: &mut Ui<'_>, index: usize| {
            built += 1;
            if self.list == List::Variable {
                let height = if index.is_multiple_of(2) { 32. } else { 24. };
                column().height(height).shrink(0.).show(ui, |ui| {
                    text_fmt(format_args!("Row {index}")).show(ui);
                });
            } else {
                text_fmt(format_args!("Row {index}")).show(ui);
            }
        };
        match self.list {
            List::Fixed => virtual_list(ui, self.count, 24., 240., None, sample),
            List::Variable => {
                variable_virtual_list(ui, self.count, 28., 240., |i| i, sample);
            }
            List::Plain => {
                scroll().size(320., 240.).show(ui, |ui| {
                    for index in 0..self.count {
                        column().key(index).height(24.).shrink(0.).show(ui, |ui| {
                            text_fmt(format_args!("Row {index}")).show(ui);
                        });
                    }
                });
            }
        }
        self.peak_row_builds = self.peak_row_builds.max(built);
    }
}

fn wheel(delta_y: f64) -> UiEvent {
    UiEvent::Wheel(WheelEvent {
        position: Point { x: 100., y: 100. },
        delta_x: 0.,
        delta_y,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Default::default(),
    })
}

fn measure(rows: usize, present: bool, list: List) {
    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(
        Rows {
            count: rows,
            list,
            peak_row_builds: 0,
        },
        clock.clone(),
    );
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    source
        .render_frame(&mut scene, &mut text, (320, 240), 1.)
        .unwrap();
    let steps = if present { 64 } else { 4096 };
    let mut samples = Vec::new();
    let mut peak_nodes = 0;
    for batch in 0..10 {
        let start = Instant::now();
        for step in 0..steps {
            clock.advance(Duration::from_millis(8)).unwrap();
            // Sweep 64 scroll steps per batch in the virtual case to exercise mounting
            // and eviction. Keep the original plain-list microbenchmark intact.
            let forward = if list != List::Plain {
                batch % 2 == 0
            } else {
                step % 2 == 0
            };
            let event = wheel(if forward { 24. } else { -24. });
            if present {
                source.prepare_for_input(&mut text, &event).unwrap();
            }
            assert!(source.handle_event(event).handled);
            if present {
                let (nodes, _, _) = source
                    .render_frame(&mut scene, &mut text, (320, 240), 1.)
                    .unwrap();
                peak_nodes = peak_nodes.max(nodes);
                if list == List::Plain {
                    assert_eq!(source.tree.last_layout_runs(), 0);
                }
            }
        }
        let elapsed = start.elapsed();
        if batch > 0 {
            samples.push(elapsed.as_secs_f64() * 1e6 / f64::from(steps));
        }
    }
    samples.sort_by(f64::total_cmp);
    let path = if list != List::Plain {
        "virtual + retained frame"
    } else if present {
        "event + retained frame"
    } else {
        "event only"
    };
    println!(
        "{list:?} {rows:4} rows  {path:24} {:8.2} us/event (median batch)",
        samples[samples.len() / 2]
    );
    if list != List::Plain {
        assert!(
            source.view().peak_row_builds < 32,
            "rows outside the window were built"
        );
        assert!(peak_nodes < 80, "too many retained nodes for one window");
        println!(
            "     peak {} row callbacks/declaration, {peak_nodes} peak retained nodes",
            source.view().peak_row_builds
        );
    }
}

fn main() {
    for rows in [100, 1000] {
        measure(rows, false, List::Plain);
        measure(rows, true, List::Plain);
    }
    for rows in [1_000, 1_000_000] {
        measure(rows, true, List::Fixed);
        measure(rows, true, List::Variable);
    }
}
