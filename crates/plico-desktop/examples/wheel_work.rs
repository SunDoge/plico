//! CPU probe for pixel wheel input through TreeSource, including pre-event layout.
//! Run with `cargo run --locked --release -p plico-desktop --example wheel_work`.
//! Timings cover event dispatch through scene generation.
use plico::VirtualClock;
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, Scene, TextContext, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use plico_tree::{prelude::*, widgets::ScrollWidget};
use std::time::{Duration, Instant};

const ROW_HEIGHT: f32 = 24.;
const VIEWPORT_HEIGHT: f32 = 360.;
const FRAMES: usize = 240;
const WARMUP: usize = 40;

struct Log {
    rows: Vec<String>,
    virtualized: bool,
    calls: usize,
}

impl TreeView for Log {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        column().width(600.).show(ui, |ui| {
            if self.virtualized {
                virtual_list(
                    ui,
                    self.rows.len(),
                    ROW_HEIGHT,
                    VIEWPORT_HEIGHT,
                    None,
                    |ui, index| {
                        text(&self.rows[index]).show(ui);
                    },
                );
            } else {
                scroll().width_full().height(VIEWPORT_HEIGHT).show(ui, |ui| {
                    for (index, line) in self.rows.iter().enumerate() {
                        column().key(index).height(ROW_HEIGHT).show(ui, |ui| {
                            text(line).show(ui);
                        });
                    }
                });
            }
        });
    }
}

fn wheel(delta_y: f64) -> UiEvent {
    UiEvent::Wheel(WheelEvent {
        position: Point { x: 20., y: 20. },
        delta_x: 0.,
        delta_y,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    })
}

fn main() {
    for (virtualized, count) in [(false, 1_000), (true, 100_000)] {
        let clock = VirtualClock::default();
        let mut source = TreeSource::with_clock(
            Log {
                rows: (0..count)
                    .map(|i| format!("Log {i}: completed operation"))
                    .collect(),
                virtualized,
                calls: 0,
            },
            clock.clone(),
        );
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (800, 600), 1.)
            .unwrap();

        let mut samples = Vec::with_capacity(FRAMES - WARMUP);
        let mut calls = 0;
        let mut max_nodes = 0;
        let mut expected_offset = 0.;
        for frame in 0..FRAMES {
            clock.advance(Duration::from_millis(16)).unwrap();
            let delta = if (frame / 60) % 2 == 0 { 48. } else { -48. };
            expected_offset += delta as f32;
            let before = source.view().calls;
            let start = Instant::now();
            source.prepare_for_event(&mut text).unwrap();
            assert!(source.handle_event(wheel(delta)).handled);
            let (nodes, _, _) = source
                .render_frame(&mut scene, &mut text, (800, 600), 1.)
                .unwrap();
            let elapsed = start.elapsed().as_nanos();
            assert!(
                source
                    .tree
                    .find_widget::<ScrollWidget>(|scroll| scroll.offset() == expected_offset)
                    .is_some(),
                "frame {frame} did not advance the viewport to {expected_offset}"
            );
            if frame >= WARMUP {
                samples.push(elapsed);
                calls += source.view().calls - before;
                max_nodes = max_nodes.max(nodes);
            }
        }
        samples.sort_unstable();
        assert_eq!(calls, if virtualized { samples.len() } else { 0 });
        if virtualized {
            assert!(max_nodes < 64);
        }

        let before = source.view().calls;
        clock.advance(Duration::from_secs(1)).unwrap();
        source
            .render_frame(&mut scene, &mut text, (800, 600), 1.)
            .unwrap();
        assert_eq!(source.view().calls, before);
        assert!(!source.has_anim());

        println!(
            "virtual={virtualized} rows={count} p50={}us p95={}us show/sample={:.2} max_nodes={max_nodes}",
            samples[samples.len() / 2] / 1000,
            samples[samples.len() * 95 / 100] / 1000,
            calls as f64 / samples.len() as f64
        );
    }
}
