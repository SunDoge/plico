//! CPU probe for pixel wheel dispatch and retained scene generation through TreeSource.
#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;

use plico::VirtualClock;
use plico_renderer::{FrameSource, Point, Scene, TextContext, UiEvent, WheelDeltaMode};
use plico_tree::{prelude::*, widgets::ScrollWidget};
use std::time::{Duration, Instant};

const ROW_HEIGHT: f32 = 24.;
const VIEWPORT_HEIGHT: f32 = 240.;
const FRAMES: usize = 240;
const WARMUP: usize = 40;
const SIZE: (u32, u32) = (800, 600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Plain,
    Fixed,
    Variable,
}

struct Log {
    list: List,
    count: usize,
    labels: Vec<String>,
    calls: usize,
    peak_virtual_rows: usize,
}

impl TreeView for Log {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        let mut built = 0;
        let mut row_label = |ui: &mut Ui<'_>, index: usize| {
            built += 1;
            text_fmt(format_args!("Log {index}: completed operation")).show(ui);
        };
        column().width(600.).show(ui, |ui| match self.list {
            List::Plain => {
                scroll()
                    .width_full()
                    .height(VIEWPORT_HEIGHT)
                    .show(ui, |ui| {
                        for (index, line) in self.labels.iter().enumerate() {
                            column().key(index).height(ROW_HEIGHT).show(ui, |ui| {
                                text(line).show(ui);
                            });
                        }
                    });
            }
            List::Fixed => {
                each(0..self.count)
                    .item_height(ROW_HEIGHT)
                    .height(VIEWPORT_HEIGHT)
                    .show(ui, row_label);
            }
            List::Variable => {
                each(0..self.count)
                    .estimated_item_height(28.)
                    .height(VIEWPORT_HEIGHT)
                    .show(ui, |ui, index| {
                        let height = if index.is_multiple_of(2) {
                            32.
                        } else {
                            ROW_HEIGHT
                        };
                        column()
                            .height(height)
                            .shrink(0.)
                            .show(ui, |ui| row_label(ui, index));
                    });
            }
        });
        self.peak_virtual_rows = self.peak_virtual_rows.max(built);
    }
}

fn wheel(delta: f64) -> UiEvent {
    wheel_events::scroll(Point { x: 20., y: 20. }, [0., delta], WheelDeltaMode::Pixel)
}

fn measure_dispatch(source: &mut TreeSource<Log>, clock: &VirtualClock) {
    const EVENTS: u32 = 4096;
    let mut batches = [0.; 9];
    for batch in 0..=batches.len() {
        let start = Instant::now();
        for index in 0..EVENTS {
            clock.advance(Duration::from_millis(8)).unwrap();
            let delta = if index % 2 == 0 { 24. } else { -24. };
            assert!(source.handle_event(wheel(delta)).handled);
        }
        if batch > 0 {
            batches[batch - 1] = start.elapsed().as_secs_f64() * 1e6 / f64::from(EVENTS);
        }
    }
    batches.sort_by(f64::total_cmp);
    println!(
        "event_only rows={} median_batch={:.2}us/event",
        source.view().count,
        batches[4]
    );
}

fn measure(list: List, count: usize) {
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(
        Log {
            list,
            count,
            labels: if list == List::Plain {
                (0..count)
                    .map(|i| format!("Log {i}: completed operation"))
                    .collect()
            } else {
                Vec::new()
            },
            calls: 0,
            peak_virtual_rows: 0,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, SIZE, 1.)
        .unwrap();
    if list == List::Plain {
        measure_dispatch(&mut source, &clock);
    }

    let mut samples = Vec::with_capacity(FRAMES - WARMUP);
    let mut calls = 0;
    let mut max_nodes = 0;
    let mut expected_offset = 0.;
    let scroll_id = source.tree.find_widget::<ScrollWidget>(|_| true).unwrap();
    for frame in 0..FRAMES {
        clock.advance(Duration::from_millis(16)).unwrap();
        let delta = if (frame / 60) % 2 == 0 { 48. } else { -48. };
        expected_offset += delta as f32;
        let before = source.view().calls;
        let event = wheel(delta);
        let start = Instant::now();
        source.prepare_for_input(&mut text, &event).unwrap();
        assert!(source.handle_event(event).handled);
        let (nodes, _, _) = source
            .render_frame(&mut scene, &mut text, SIZE, 1.)
            .unwrap();
        let elapsed = start.elapsed().as_nanos();
        let scroll = source
            .tree
            .mounted_widget(scroll_id)
            .unwrap()
            .as_any()
            .downcast_ref::<ScrollWidget>()
            .unwrap();
        assert_eq!(scroll.offset(), expected_offset, "{list:?} frame {frame}");
        if list == List::Plain {
            assert_eq!(source.tree.last_layout_runs(), 0);
        }
        if frame >= WARMUP {
            samples.push(elapsed);
            calls += source.view().calls - before;
            max_nodes = max_nodes.max(nodes);
        }
    }
    samples.sort_unstable();
    match list {
        List::Plain => assert_eq!(calls, 0),
        List::Fixed => assert_eq!(calls, samples.len()),
        List::Variable => assert!(calls >= samples.len()),
    }
    if list != List::Plain {
        assert!(
            source.view().peak_virtual_rows < 32,
            "{list:?} built too many rows"
        );
        assert!(max_nodes < 80, "{list:?} retained too many nodes");
    }
    let before = source.view().calls;
    clock.advance(Duration::from_secs(1)).unwrap();
    source
        .render_frame(&mut scene, &mut text, SIZE, 1.)
        .unwrap();
    assert_eq!(source.view().calls, before);
    assert!(!source.has_anim());

    println!(
        "{list:?} rows={count} p50={}us p95={}us show/sample={:.2} peak_virtual_rows={} max_nodes={max_nodes}",
        samples[samples.len() / 2] / 1000,
        samples[samples.len() * 95 / 100] / 1000,
        calls as f64 / samples.len() as f64,
        source.view().peak_virtual_rows,
    );
}

fn main() {
    measure(List::Plain, 1000);
    measure(List::Fixed, 1_000_000);
    measure(List::Variable, 1_000_000);
}
