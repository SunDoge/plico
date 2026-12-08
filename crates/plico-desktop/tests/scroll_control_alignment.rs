#[path = "../../../tests/support/wheel.rs"]
mod wheel;

#[cfg(feature = "wgpu")]
#[path = "../../../tests/support/pointer.rs"]
mod pointer;

use plico::VirtualClock;
use plico_renderer::{FrameSource, PaintCommand, Point, Scene, TextContext, WheelDeltaMode};
use plico_tree::prelude::*;
use std::time::Duration;

const SWITCH_LABEL: &str = "Send a notification when downloads finish";

#[derive(Default)]
struct Controls {
    checked: bool,
}

impl TreeView for Controls {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            scroll().size(280., 173.).show(ui, |ui| {
                button("Open downloads").size(201., 47.).show(ui);
                switch(SWITCH_LABEL, &mut self.checked)
                    .width(131.)
                    .font_size(15.)
                    .show(ui);
                box_().size(260., 576.).show(ui);
            });
        });
    }
}

fn wheel_event(delta: f64, mode: WheelDeltaMode) -> plico_renderer::UiEvent {
    wheel::scroll(Point { x: 250., y: 80. }, [0., delta], mode)
}

#[cfg(feature = "wgpu")]
struct PixelReplay {
    incremental: plico_wgpu::Renderer,
    full: plico_wgpu::Renderer,
}

#[cfg(feature = "wgpu")]
impl PixelReplay {
    fn new() -> Self {
        let incremental = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
        let mut full = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
        full.force_no_occlusion_culling(true);
        Self { incremental, full }
    }

    fn compare(&mut self, scene: &Scene, size: [u32; 2], delta: f64, scale: f64) -> usize {
        let incremental = self
            .incremental
            .render_scene(scene, size, [1.; 4], true)
            .unwrap();
        let reference = self
            .full
            .render_scene(&scene.flattened(), size, [1.; 4], false)
            .unwrap();
        if incremental != reference {
            assert_eq!(incremental.len(), reference.len());
            let first = incremental
                .as_chunks::<4>()
                .0
                .iter()
                .zip(reference.as_chunks::<4>().0)
                .position(|(actual, expected)| actual != expected)
                .unwrap();
            panic!(
                "pixel ({}, {}) diverged at delta {delta}, scale {scale}: {:?} versus {:?}",
                first % size[0] as usize,
                first / size[0] as usize,
                &incremental[first * 4..first * 4 + 4],
                &reference[first * 4..first * 4 + 4]
            );
        }
        self.incremental
            .prepare_scene(scene, size)
            .unwrap()
            .storage_stats()
            .draws
    }
}

#[cfg(feature = "wgpu")]
#[test]
#[ignore = "requires a working wgpu adapter"]
fn switch_matches_full_replay_through_fractional_scroll() {
    let mut replay = PixelReplay::new();
    for scale in [1., 1.5] {
        let mut source = TreeSource::new(Controls::default()).with_background(peniko::Color::WHITE);
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let size = [(360. * scale) as u32, (200. * scale) as u32];
        let mut counts = Vec::new();
        for delta in [0., 5.5, 24.25, 35.75, 60.5, 230.25, -39.75, -316.5] {
            if delta != 0. {
                assert!(
                    source
                        .handle_event(wheel_event(delta, WheelDeltaMode::Pixel))
                        .handled
                );
            }
            source
                .render_frame(&mut scene, &mut text, (360, 200), scale)
                .unwrap();
            counts.push(replay.compare(&scene, size, delta, scale));
        }
        assert!(
            counts[5] < counts[0],
            "offscreen switch must be culled during preparation: {counts:?}"
        );
    }
}

#[cfg(feature = "wgpu")]
#[test]
#[ignore = "requires a working wgpu adapter"]
fn sliders_keep_ticks_and_pressed_lens_at_scroll_edges() {
    use plico_renderer::{Modifiers, PointerButton, PointerPhase};

    struct Sliders {
        value: f64,
        low: f64,
        high: f64,
        vertical: f64,
    }

    impl TreeView for Sliders {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(280., 173.).show(ui, |ui| {
                    slider("Stepped", &mut self.value, 0. ..=10.)
                        .step(1.)
                        .size(220., 28.)
                        .show(ui);
                    range_slider("Range", &mut self.low, &mut self.high, 0. ..=10.)
                        .step(1.)
                        .size(220., 30.)
                        .show(ui);
                    slider("Vertical", &mut self.vertical, 0. ..=10.)
                        .step(1.)
                        .vertical(true)
                        .size(28., 92.)
                        .show(ui);
                    box_().size(220., 400.).show(ui);
                });
            });
        }
    }

    let mut replay = PixelReplay::new();
    for scale in [1., 1.5] {
        let mut source = TreeSource::new(Sliders {
            value: 0.,
            low: 2.,
            high: 10.,
            vertical: 10.,
        })
        .with_background(peniko::Color::WHITE);
        source
            .tree
            .set_display_preferences(plico::DisplayPreferences {
                reduce_motion: true,
                ..Default::default()
            });
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let size = [(360. * scale) as u32, (200. * scale) as u32];
        source
            .render_frame(&mut scene, &mut text, (360, 200), scale)
            .unwrap();
        let resting = scene.flattened();
        let target = Point { x: 10., y: 14. };
        assert!(
            source
                .dispatch(
                    &mut text,
                    pointer::event(
                        PointerPhase::Down,
                        target,
                        Some(PointerButton::Primary),
                        1,
                        Modifiers::empty()
                    )
                )
                .handled
        );
        let mut counts = Vec::new();
        for delta in [0., 12.25, 18.5, 82.75, 102.25, -215.75] {
            if delta != 0. {
                assert!(
                    source
                        .dispatch(&mut text, wheel_event(delta, WheelDeltaMode::Pixel))
                        .handled
                );
            }
            source
                .render_frame(&mut scene, &mut text, (360, 200), scale)
                .unwrap();
            if delta == 0. {
                assert_ne!(scene.flattened(), resting);
            }
            assert!(source.has_primary_pointer_capture());
            counts.push(replay.compare(&scene, size, delta, scale));
        }
        assert!(
            counts[4] < counts[0],
            "offscreen controls must be culled during preparation: {counts:?}"
        );
    }
}

fn same_paint_command(actual: &PaintCommand, expected: &PaintCommand) -> bool {
    if actual == expected {
        return true;
    }
    let (
        PaintCommand::GlyphRun { font, .. },
        PaintCommand::GlyphRun {
            font: expected_font,
            ..
        },
    ) = (actual, expected)
    else {
        return false;
    };
    if font.index != expected_font.index || font.data.as_ref() != expected_font.data.as_ref() {
        return false;
    }
    // Independent TextContexts can assign different blob IDs to the same font.
    let mut actual = actual.clone();
    if let PaintCommand::GlyphRun { font, .. } = &mut actual {
        font.clone_from(expected_font);
    }
    &actual == expected
}

#[test]
fn projected_control_alignment_matches_full_layout_during_scroll() {
    let clock = VirtualClock::default();
    let mut projected = TreeSource::with_clock(Controls::default(), clock.clone());
    let mut full = TreeSource::with_clock(Controls::default(), clock.clone());
    let (mut projected_text, mut full_text) = (TextContext::new(), TextContext::new());
    let (mut actual, mut reference) = (Scene::new(), Scene::new());
    projected.set_semantics_enabled(true);
    full.set_semantics_enabled(true);
    projected
        .render_frame(&mut actual, &mut projected_text, (640, 480), 1.)
        .unwrap();
    full.render_frame(&mut reference, &mut full_text, (640, 480), 1.)
        .unwrap();
    for delta in [75., 64., -82.] {
        for source in [&mut projected, &mut full] {
            assert!(
                source
                    .handle_event(wheel_event(delta, WheelDeltaMode::Line))
                    .handled
            );
        }
        for step in 0..10 {
            clock.advance(Duration::from_millis(16)).unwrap();
            if step == 4 {
                projected_text.clear_caches();
                full_text.clear_caches();
            }
            projected
                .render_frame(&mut actual, &mut projected_text, (640, 480), 1.)
                .unwrap();
            full.render_frame(&mut reference, &mut full_text, (641 + step % 2, 480), 1.)
                .unwrap();
            assert!(full.tree.last_layout_runs() > 0);
            if step == 4 {
                assert!(projected.tree.last_layout_runs() > 0);
            } else {
                assert_eq!(projected.tree.last_layout_runs(), 0);
            }
            for label in ["Open downloads", SWITCH_LABEL] {
                let bounds = |source: &mut TreeSource<Controls>| {
                    let semantics = source.semantics();
                    semantics
                        .nodes
                        .iter()
                        .find(|node| node.label.as_deref() == Some(label))
                        .unwrap()
                        .bounds
                };
                assert_eq!(bounds(&mut projected), bounds(&mut full));
            }
            let actual = actual.project_scroll_paint().unwrap();
            let reference = reference.project_scroll_paint().unwrap();
            let actual_hint = actual.scroll_paint().unwrap();
            let reference_hint = reference.scroll_paint().unwrap();
            assert_eq!(actual_hint.offset, reference_hint.offset);
            let painted = &actual.commands[actual_hint.clip..=actual_hint.close];
            let expected = &reference.commands[reference_hint.clip..=reference_hint.close];
            assert_eq!(painted.len(), expected.len());
            for (actual, expected) in painted.iter().zip(expected) {
                assert!(
                    same_paint_command(actual, expected),
                    "scroll paint differs at step {step}, delta {delta}: {actual:?} versus {expected:?}"
                );
            }
        }
    }
}
