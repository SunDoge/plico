#[path = "../../../tests/support/wheel.rs"]
mod wheel;

#[cfg(feature = "wgpu")]
#[path = "../../../tests/support/pointer.rs"]
mod pointer;

use plico::{VirtualClock, prelude::*};
use plico_desktop::{HostView, Source};
use plico_renderer::{FrameSource, Point, Scene, TextContext, WheelDeltaMode};
use std::time::Duration;

const SWITCH_LABEL: &str = "Send a notification when downloads finish";

#[cfg(feature = "wgpu")]
fn unbounded_control_scene<V: HostView>(
    source: &Source<V>,
    expected: &mut Scene,
    text: &mut TextContext,
    scale: f64,
) {
    let mut unbounded = source.placed_nodes().to_vec();
    for node in &mut unbounded {
        if let Some(widget) = &mut node.paint.widget {
            // Mutable access removes the declaration but leaves commands intact.
            let widget = std::sync::Arc::make_mut(widget);
            let _ = widget.commands.as_mut_slice();
        }
    }
    plico_renderer::scene::build_presented_scene_scaled_layers(
        expected,
        &[&unbounded],
        text,
        360,
        200,
        peniko::Color::WHITE,
        scale,
    );
}

#[test]
#[cfg(feature = "wgpu")]
#[ignore = "requires a working wgpu adapter"]
fn bounded_switch_matches_unculled_pixels_through_fractional_scroll() {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let bg = peniko::Color::WHITE;
    for scale in [1., 1.5] {
        let mut source = Source::new(Controls::default()).with_background(bg);
        let mut text = TextContext::new();
        let (mut actual, mut expected) = (Scene::new(), Scene::new());
        source
            .render_frame(&mut actual, &mut text, (360, 200), scale)
            .unwrap();
        let mut culled = false;
        for delta in [5.5, 24.25, 35.75, 60.5, 230.25, -39.75, -316.5] {
            assert!(
                source
                    .handle_event(wheel::scroll(
                        Point { x: 20., y: 20. },
                        [0., delta],
                        WheelDeltaMode::Pixel,
                    ))
                    .handled
            );
            source
                .render_frame(&mut actual, &mut text, (360, 200), scale)
                .unwrap();
            unbounded_control_scene(&source, &mut expected, &mut text, scale);
            let shadow_count = |scene: &Scene| {
                scene
                    .flattened()
                    .commands
                    .iter()
                    .filter(|command| {
                        matches!(command, plico_renderer::PaintCommand::BoxShadow { .. })
                    })
                    .count()
            };
            culled |= shadow_count(&actual) < shadow_count(&expected);
            let size = [(360. * scale) as u32, (200. * scale) as u32];
            let frame = renderer.render_scene(&actual, size, [1.; 4], true).unwrap();
            let full = oracle
                .render_scene(&expected, size, [1.; 4], false)
                .unwrap();
            assert!(frame == full, "delta={delta}, scale={scale}");
        }
        assert!(
            culled,
            "the list never culled an offscreen switch at {scale}×"
        );
    }
}

#[test]
#[cfg(feature = "wgpu")]
#[ignore = "requires a working wgpu adapter"]
fn bounded_sliders_keep_ticks_and_pressed_lens_at_scroll_edges() {
    use plico_renderer::{Modifiers, PointerButton, PointerPhase};

    struct Sliders {
        value: f64,
        low: f64,
        high: f64,
        vertical: f64,
    }
    impl HostView for Sliders {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(280.).height(173.).scroll_y(true)
                + |cx| {
                    step_slider(cx, "Stepped", &mut self.value, 0. ..=10., 1.)
                        .width(220.)
                        .height(28.)
                        .shrink(0.)
                        .motion(Motion::None);
                    range_slider(cx, "Range", &mut self.low, &mut self.high, 0. ..=10.)
                        .width(220.)
                        .height(30.)
                        .shrink(0.)
                        .step(1.);
                    step_slider(cx, "Vertical", &mut self.vertical, 0. ..=10., 1.)
                        .vertical(true)
                        .width(28.)
                        .height(92.)
                        .shrink(0.);
                    column(cx).width(220.).height(400.).shrink(0.).end();
                };
        }
    }
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    for scale in [1., 1.5] {
        let mut source = Source::new(Sliders {
            value: 0.,
            low: 2.,
            high: 10.,
            vertical: 10.,
        })
        .with_background(peniko::Color::WHITE);
        source.set_reduced_motion(true);
        let mut text = TextContext::new();
        let (mut actual, mut expected) = (Scene::new(), Scene::new());
        let render = |source: &mut Source<Sliders>, actual: &mut Scene, text: &mut TextContext| {
            source
                .render_frame(actual, text, (360, 200), scale)
                .unwrap();
        };
        render(&mut source, &mut actual, &mut text);
        let resting = actual.flattened();
        assert!(
            source
                .handle_event(pointer::event(
                    PointerPhase::Down,
                    Point { x: 10., y: 14. },
                    Some(PointerButton::Primary),
                    1,
                    Modifiers::empty(),
                ))
                .handled
        );
        render(&mut source, &mut actual, &mut text);
        assert_ne!(actual.flattened(), resting);
        let mut culled = false;
        for delta in [0., 12.25, 18.5, 82.75, 102.25, -215.75] {
            if delta != 0. {
                assert!(
                    source
                        .handle_event(wheel::scroll(
                            Point { x: 250., y: 80. },
                            [0., delta],
                            WheelDeltaMode::Pixel,
                        ))
                        .handled
                );
                render(&mut source, &mut actual, &mut text);
            }
            unbounded_control_scene(&source, &mut expected, &mut text, scale);
            culled |= actual.flattened().commands.len() < expected.flattened().commands.len();
            let size = [(360. * scale) as u32, (200. * scale) as u32];
            let frame = renderer.render_scene(&actual, size, [1.; 4], true).unwrap();
            let full = oracle
                .render_scene(&expected, size, [1.; 4], false)
                .unwrap();
            assert!(frame == full, "delta={delta}, scale={scale}");
        }
        assert!(culled);
    }
}

#[derive(Default)]
struct Controls {
    checked: bool,
}

impl HostView for Controls {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).width(280.).height(173.).scroll_y(true)
            + |cx| {
                button(cx).text("Open downloads").width(201.).height(47.);
                switch(cx, SWITCH_LABEL, &mut self.checked)
                    .width(131.)
                    .font_size(15);
                for row in 0_usize..24 {
                    column(cx).key(row).width(260.).height(24.).shrink(0.)
                        + |cx| {
                            text(cx, "Filler").height(24.);
                        };
                }
            };
    }
}

#[test]
fn projected_control_alignment_matches_full_layout_during_scroll() {
    let clock = VirtualClock::default();
    let mut projected = Source::with_clock(Controls::default(), clock.clone());
    let mut full = Source::with_clock(Controls::default(), clock.clone());
    let (mut projected_text, mut full_text) = (TextContext::new(), TextContext::new());
    projected
        .render_frame(&mut Scene::new(), &mut projected_text, (640, 480), 1.)
        .unwrap();
    full.render_frame(&mut Scene::new(), &mut full_text, (640, 480), 1.)
        .unwrap();
    for delta in [75., 64., -82.] {
        for source in [&mut projected, &mut full] {
            assert!(
                source
                    .handle_event(wheel::scroll(
                        Point { x: 20., y: 20. },
                        [0., delta],
                        WheelDeltaMode::Line,
                    ))
                    .handled,
                "delta {delta}, ports {:?}",
                source
                    .placed_nodes()
                    .iter()
                    .filter(|n| n.scroll.scrollable[1])
                    .map(|n| n.scroll)
                    .collect::<Vec<_>>()
            );
        }
        for step in 0..10 {
            clock.advance(Duration::from_millis(16)).unwrap();
            if step == 4 {
                projected_text.clear_caches();
                full_text.clear_caches();
            }
            projected
                .render_frame(&mut Scene::new(), &mut projected_text, (640, 480), 1.)
                .unwrap();
            full.render_frame(&mut Scene::new(), &mut full_text, (641 + step % 2, 480), 1.)
                .unwrap();
            let diagnostics = projected.frame_diagnostics().backend;
            assert!(full.frame_diagnostics().backend.layout_runs > 0);
            if step == 4 {
                assert!(diagnostics.control_metric_builds > 0);
            } else {
                assert_eq!(diagnostics.layout_runs, 0);
            }

            for label in ["Open downloads", SWITCH_LABEL] {
                let actual = projected
                    .placed_nodes()
                    .iter()
                    .find(|node| node.paint.text.as_deref() == Some(label))
                    .unwrap();
                let expected = full
                    .placed_nodes()
                    .iter()
                    .find(|node| node.paint.text.as_deref() == Some(label))
                    .unwrap();
                assert_eq!(actual.rect, expected.rect);
                assert_eq!(actual.content_origin, expected.content_origin);
                assert_eq!(actual.paint.widget, expected.paint.widget);
            }
        }
    }
}
