use plico::{VirtualClock, prelude::*};
use plico_renderer::{FrameSource, Point, Scene, SemanticRole, TextContext};
use plico_runtime::{HostView, Source};
use std::time::{Duration, Instant};

#[derive(Default)]
struct MovingPanel {
    offset: f32,
    opacity: f32,
    color_changed: bool,
}

impl HostView for MovingPanel {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(40.)
            .height(40.)
            .background(if self.color_changed {
                Color::Panel
            } else {
                Color::Accent
            })
            .opacity(1. - self.opacity)
            .translate(self.offset, 0.)
            .transition(200)
            .children(|cx| {
                button(cx).text("Target").width(36.).height(40.);
            });
    }
}

#[test]
fn retained_motion_moves_paint_hit_and_semantics_then_falls_back_for_color() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(MovingPanel::default(), clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let render = |source: &mut Source<MovingPanel>, text: &mut TextContext, scene: &mut Scene| {
        source.render_frame(scene, text, (240, 120), 1.).unwrap();
    };
    let bounds = |source: &Source<MovingPanel>| {
        source
            .semantics()
            .node_by_role(SemanticRole::Button, "Target", None)
            .unwrap()
            .bounds
    };
    render(&mut source, &mut text, &mut scene);
    let original = bounds(&source);
    let left = Point {
        x: f64::from(original[0]) + 8.,
        y: f64::from(original[1]) + 8.,
    };
    let id = source.hit_test(left).unwrap();
    source.update(|panel| {
        panel.offset = 100.;
        panel.opacity = 0.6;
    });
    render(&mut source, &mut text, &mut scene);
    clock.advance(Duration::from_millis(100)).unwrap();
    render(&mut source, &mut text, &mut scene);
    let motion = source.frame_diagnostics().backend;
    assert_eq!(motion.sync_visits, 0);
    assert_eq!(motion.layout_runs, 0);
    assert_eq!(bounds(&source)[0], original[0] + 50.);
    assert_eq!(
        source.hit_test(Point {
            x: left.x + 50.,
            y: left.y
        }),
        Some(id)
    );
    assert_eq!(source.hit_test(left), None);
    assert!(source.placed_nodes().iter().any(|node| {
        node.paint.text.as_deref() == Some("Target") && (node.world_opacity - 0.7).abs() < 1e-6
    }));

    // Interrupt the motion with a color change. At its midpoint, the target's
    // location and its parent's background must both reflect the new sample.
    source.update(|panel| {
        panel.color_changed = true;
        panel.offset = 150.;
    });
    render(&mut source, &mut text, &mut scene);
    let background = |source: &Source<MovingPanel>| {
        source
            .placed_nodes()
            .iter()
            .find(|node| node.paint.opacity < 1.)
            .unwrap()
            .paint
            .background
    };
    let previous_background = background(&source);
    clock.advance(Duration::from_millis(100)).unwrap();
    render(&mut source, &mut text, &mut scene);
    assert!(source.frame_diagnostics().backend.sync_visits > 0);
    assert_eq!(bounds(&source)[0], original[0] + 100.);
    assert_ne!(background(&source), previous_background);
    clock.advance(Duration::from_millis(100)).unwrap();
    render(&mut source, &mut text, &mut scene);
    assert!(!source.has_anim());
    assert_eq!(bounds(&source)[0], original[0] + 150.);
}

struct MotionBoard {
    rows: u64,
    columns: u64,
    moved: bool,
}

impl HostView for MotionBoard {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).gap(4).children(|cx| {
            for y in 0..self.rows {
                cx.keyed(y, |cx| {
                    row(cx).gap(4).children(|cx| {
                        for x in 0..self.columns {
                            cx.keyed(x, |cx| {
                                column(cx)
                                    .width(12.)
                                    .height(12.)
                                    .background(Color::Accent)
                                    .opacity(if self.moved { 0.4 } else { 1. })
                                    .translate(if self.moved { 3. } else { 0. }, 0.)
                                    .transition(200)
                                    .children(|_| {});
                            });
                        }
                    });
                });
            }
        });
    }
}

#[test]
#[ignore = "release benchmark"]
fn profile_style_motion_frames() {
    const SAMPLES: usize = 200;
    let step = Duration::from_millis(8);
    for (rows, columns) in [(8, 16), (32, 64)] {
        let clock = VirtualClock::default();
        let mut source = Source::with_clock(
            MotionBoard {
                rows,
                columns,
                moved: false,
            },
            clock.clone(),
        );
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        let size = (1100, 600);
        source
            .render_frame(&mut scene, &mut text, size, 1.)
            .unwrap();
        let mut updates = Vec::with_capacity(SAMPLES);
        let mut samples = Vec::with_capacity(SAMPLES);
        let mut phases_micros: [Vec<_>; 3] = std::array::from_fn(|_| Vec::with_capacity(SAMPLES));
        for frame in 0..SAMPLES + 20 {
            source.update(|board| board.moved = !board.moved);
            clock.advance(step).unwrap();
            let start = Instant::now();
            source
                .render_frame(&mut scene, &mut text, size, 1.)
                .unwrap();
            let update_time = start.elapsed();
            assert!(source.has_anim());

            let declarations = source.batch_stats().declaration_passes;
            clock.advance(step).unwrap();
            let start = Instant::now();
            let (_, _, encode_ms) = source
                .render_frame(&mut scene, &mut text, size, 1.)
                .unwrap();
            let sample_time = start.elapsed();
            let backend = source.frame_diagnostics().backend;
            assert_eq!(backend.presentation_visits, (rows * columns) as usize);
            assert_eq!(backend.layout_runs, 0);
            assert_eq!(source.batch_stats().declaration_passes, declarations);
            if frame >= 20 {
                updates.push(update_time);
                samples.push(sample_time);
                phases_micros[0].push(backend.sync_micros);
                phases_micros[1].push(backend.layout_micros);
                phases_micros[2].push((encode_ms * 1000.) as u128);
            }
        }
        clock.advance(Duration::from_secs(1)).unwrap();
        source
            .render_frame(&mut scene, &mut text, size, 1.)
            .unwrap();
        assert!(!source.has_anim());
        updates.sort_unstable();
        samples.sort_unstable();
        eprintln!(
            "{} tiles: update p50 {:?} p95 {:?}, animation-only p50 {:?} p95 {:?}",
            rows * columns,
            updates[SAMPLES / 2],
            updates[SAMPLES * 95 / 100],
            samples[SAMPLES / 2],
            samples[SAMPLES * 95 / 100],
        );
        let [sync, placement, encode] = phases_micros.map(|mut phase| {
            phase.sort_unstable();
            phase[SAMPLES / 2]
        });
        eprintln!(
            "  animation-only phases p50: sync {sync} µs, backend layout and placement {placement} µs, Scene encode {encode} µs"
        );
    }
}
