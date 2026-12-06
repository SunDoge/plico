#[path = "../../../tests/support/wheel.rs"]
mod wheel;

use plico::{VirtualClock, prelude::*};
use plico_renderer::{FrameSource, Point, Scene, TextContext, WheelDeltaMode};
use plico_runtime::{HostView, Source};
use std::time::Duration;

const SIDEBAR_SWITCHES: usize = 64;

#[derive(Default)]
struct Split {
    enabled: bool,
    extra_action: bool,
}

impl HostView for Split {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        row(cx).width(450.).height(160.).gap(12)
            + |cx| {
                column(cx).width(220.).height(160.).scroll_y(true)
                    + |cx| {
                        button(cx).text("Downloads").width(170.).height(30.);
                        if self.extra_action {
                            button(cx).text("Retry all").width(170.).height(24.);
                        }
                        for row in 0_usize..12 {
                            column(cx).key(row).width(90.).height(22.).shrink(0.)
                                + |cx| {
                                    column(cx).width(90.).height(22.).translate(100., 0.)
                                        + |cx| {
                                            button(cx)
                                                .text(format!("Queue {row}"))
                                                .width(90.)
                                                .height(22.);
                                        };
                                };
                        }
                        switch(cx, "Include completed", &mut false).width(170.);
                    };
                column(cx).width(195.).height(160.).scroll_y(true)
                    + |cx| {
                        switch(
                            cx,
                            "A longer label that wraps in the sidebar",
                            &mut self.enabled,
                        )
                        .width(170.);
                        for row in 0_usize..40 {
                            column(cx).key(row).height(22.).shrink(0.)
                                + |cx| {
                                    text!(cx, "History {row}");
                                };
                        }
                        for row in 0..SIDEBAR_SWITCHES {
                            cx.keyed(row, |cx| {
                                switch(cx, "Details", &mut false).width(170.);
                            });
                        }
                    };
            };
    }
}

fn render(source: &mut Source<Split>, scene: &mut Scene, text: &mut TextContext, width: u32) {
    source.render_frame(scene, text, (width, 360), 1.).unwrap();
}

fn wheel(source: &mut Source<Split>, x: f64, delta: f64) {
    assert!(
        source
            .handle_event(wheel::scroll(
                Point { x, y: 90. },
                [0., delta],
                WheelDeltaMode::Pixel,
            ))
            .handled
    );
}

#[test]
fn split_scroll_projection_matches_full_placement_and_falls_back_for_two_ports() {
    let clock = VirtualClock::default();
    let mut projected = Source::with_clock(Split::default(), clock.clone());
    let mut full = Source::with_clock(Split::default(), clock.clone());
    let (mut projected_text, mut full_text) = (TextContext::new(), TextContext::new());
    let (mut projected_scene, mut full_scene) = (Scene::new(), Scene::new());
    render(
        &mut projected,
        &mut projected_scene,
        &mut projected_text,
        600,
    );
    render(&mut full, &mut full_scene, &mut full_text, 600);
    let probe = Point { x: 105., y: 34.25 };
    let initial_hit = projected.hit_test(probe);
    assert!(initial_hit.is_some());
    let rebuilds = projected.frame_diagnostics().hit_test.rebuilds;

    for (step, (left, right)) in [(19.25, 0.), (14.5, 0.), (-3.5, 12.25), (7., 0.)]
        .into_iter()
        .enumerate()
    {
        clock.advance(Duration::from_millis(16)).unwrap();
        for source in [&mut projected, &mut full] {
            wheel(source, 85., left);
            if right != 0. {
                wheel(source, 300., right);
            }
        }
        render(
            &mut projected,
            &mut projected_scene,
            &mut projected_text,
            600,
        );
        render(
            &mut full,
            &mut full_scene,
            &mut full_text,
            601 + u32::try_from(step % 2).unwrap(),
        );

        let work = projected.frame_diagnostics().backend;
        let full_work = full.frame_diagnostics().backend;
        let visits = work.flatten_visits;
        let nodes = projected.placed_nodes();
        assert!(visits > 0);
        if right == 0. {
            assert!(visits < nodes.len() / 2);
            assert_eq!(work.control_align_checks, 1);
            assert_eq!(
                work.control_align_checks + SIDEBAR_SWITCHES + 1,
                full_work.control_align_checks
            );
        } else {
            assert_eq!(visits, nodes.len());
            assert_eq!(work.control_align_checks, full_work.control_align_checks);
        }
        let expected = full.placed_nodes();
        assert_eq!(nodes.len(), expected.len());
        // The full-layout oracle varies its surface width to force placement.
        // The application panes are fixed width, but the shell root is not.
        for (actual, expected) in nodes.iter().zip(expected).skip(1) {
            assert_eq!(actual.node_id, expected.node_id);
            assert_eq!(actual.rect, expected.rect);
            assert_eq!(actual.content_origin, expected.content_origin);
            assert_eq!(actual.world_transform, expected.world_transform);
            assert_eq!(actual.clip, expected.clip);
            assert_eq!(actual.scroll, expected.scroll);
        }
        for x in [30., 105., 200., 227., 260., 440.] {
            for y in [0., 19., 34.25, 97.5, 159.9, 160.] {
                let point = Point { x, y };
                assert_eq!(projected.hit_test(point), full.hit_test(point), "{point:?}");
            }
        }
        if step == 0 {
            let moved_hit = projected.hit_test(probe);
            assert!(moved_hit.is_some());
            assert_ne!(moved_hit, initial_hit);
        }
        assert_eq!(projected.frame_diagnostics().hit_test.rebuilds, rebuilds);
    }
    projected.update(|view| view.extra_action = true);
    render(
        &mut projected,
        &mut projected_scene,
        &mut projected_text,
        600,
    );
    assert!(projected.hit_test(probe).is_some());
    assert_eq!(
        projected.frame_diagnostics().hit_test.rebuilds,
        rebuilds + 1
    );
}
