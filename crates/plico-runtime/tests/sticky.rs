//! Sticky headers: the top edge stays in the scroll port until its parent
//! pushes it away.
#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;
use plico::prelude::*;
use plico_renderer::{FrameSource, Point, Scene, TextContext, UiEvent, WheelDeltaMode};
use plico_runtime::{HostView, Source};

struct Demo;

impl HostView for Demo {
    fn show(&mut self, cx: &mut UiContext) {
        let _ = column(cx).width(300.).height(200.).scroll_y(true)
            + |cx| {
                let _ = column(cx)
                    .sticky(8.)
                    .scale(1., 0.5)
                    .height(30.)
                    .shrink(0.)
                    .width_percent(100.)
                    .background(Color::Literal(0x334455))
                    + |cx| {
                        text(cx, "Header")
                            .font_size(16)
                            .color(Color::Literal(0xffffff));
                    };
                for i in 0..20 {
                    let _ = row(cx).height(30.).shrink(0.).width_percent(100.)
                        + |cx| {
                            text!(cx, "Row {i}");
                        };
                }
            };
    }
}

fn wheel(y: f64) -> UiEvent {
    wheel_events::scroll(Point { x: 150., y }, [0., 100.], WheelDeltaMode::Pixel)
}

fn placed_y(source: &Source<Demo>, sticky: bool) -> f32 {
    source
        .placed_nodes()
        .iter()
        .find(|node| {
            if sticky {
                node.paint.sticky_insets.top() == Some(8.)
            } else {
                node.paint.text.as_deref() == Some("Header")
            }
        })
        .map(|node| node.rect[1])
        .expect("the sticky header and its text are placed")
}

#[test]
fn header_sticks_to_the_port_top_within_its_parent() {
    let mut source = Source::new(Demo);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 300, 200);
    assert!((placed_y(&source, true) - 8.).abs() < 0.1);
    let text_before = placed_y(&source, false);

    source.handle_event(wheel(100.));
    source.build_frame(&mut text, 300, 200);
    assert!(
        (placed_y(&source, true) - 8.).abs() < 0.1,
        "sticks while scrolling"
    );
    assert!(
        (placed_y(&source, false) - text_before).abs() < 0.1,
        "the header's children move with it"
    );

    // Scaling around the header's center must use its pinned position.
    let header = source
        .placed_nodes()
        .iter()
        .find(|p| p.paint.sticky_insets.top().is_some())
        .unwrap();
    let transform = plico_renderer::scene::resolve_node_transform(header, kurbo::Affine::IDENTITY);
    assert_eq!(header.world_transform, transform);
    let label = source
        .placed_nodes()
        .iter()
        .find(|p| p.paint.text.as_deref() == Some("Header"))
        .unwrap();
    assert_eq!(label.world_transform, transform);

    source.handle_event(wheel(100.));
    source.handle_event(wheel(100.));
    source.handle_event(wheel(100.));
    source.handle_event(wheel(100.));
    source.handle_event(wheel(100.));
    source.build_frame(&mut text, 300, 200);
    let header = source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.sticky_insets.top() == Some(8.))
        .unwrap();
    let parent = source
        .placed_nodes()
        .iter()
        .find(|node| node.node_id == header.parent_node_id.unwrap())
        .unwrap();
    assert!(header.rect[1] >= 0.);
    assert!(
        header.rect[3] <= parent.rect[3] + 0.1,
        "the parent pushes the header away at the end"
    );
}

#[test]
fn footer_follows_its_section_and_top_wins_when_both_insets_cannot_fit() {
    struct Sections;
    impl HostView for Sections {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(200.)
                .height(200.)
                .scroll_y(true)
                .children(|cx| {
                    column(cx).shrink(0.).children(|cx| {
                        column(cx).height(500.).shrink(0.).end();
                        column(cx).height(20.).shrink(0.).sticky_bottom(0.).end();
                    });
                    column(cx).shrink(0.).children(|cx| {
                        column(cx)
                            .height(150.)
                            .shrink(0.)
                            .sticky(10.)
                            .sticky_bottom(60.)
                            .end();
                        column(cx).height(600.).shrink(0.).end();
                    });
                });
        }
    }
    let mut source = Source::new(Sections);
    let mut text = TextContext::new();
    let mut check = |ticks, inset, expected: f32| {
        for _ in 0..ticks {
            source.handle_event(wheel(100.));
        }
        source.build_frame(&mut text, 200, 200);
        let node = source
            .placed_nodes()
            .iter()
            .find(|node| node.paint.sticky_insets.bottom() == Some(inset))
            .unwrap();
        assert!((node.rect[1] - expected).abs() < 0.1, "{:?}", node.rect);
    };
    check(0, 0., 180.);
    check(4, 0., 100.);
    check(2, 60., 10.);
}

#[test]
fn trailing_edge_and_conflicting_insets_mirror_in_rtl() {
    struct Horizontal(Direction, bool);
    impl HostView for Horizontal {
        fn show(&mut self, cx: &mut UiContext) {
            row(cx)
                .direction(self.0)
                .width(200.)
                .height(80.)
                .scroll_x(true)
                .children(|cx| {
                    row(cx).width(600.).shrink(0.).children(|cx| {
                        column(cx).width(360.).shrink(0.).end();
                        let cell = column(cx)
                            .width(60.)
                            .height(40.)
                            .shrink(0.)
                            .sticky_inline_end(20.);
                        if self.1 {
                            cell.sticky_inline_start(150.).end();
                        } else {
                            cell.end();
                        }
                    });
                });
        }
    }
    for direction in [Direction::Ltr, Direction::Rtl] {
        for both in [false, true] {
            let mut source = Source::new(Horizontal(direction, both));
            let mut text = TextContext::new();
            for step in 0..=3 {
                source.build_frame(&mut text, 200, 80);
                let node = source
                    .placed_nodes()
                    .iter()
                    .find(|n| n.paint.sticky_insets.inline_end().is_some())
                    .unwrap();
                let logical = if both {
                    150.
                } else {
                    (360_f32 - step as f32 * 100.).min(120.)
                };
                let x = if direction == Direction::Rtl {
                    140. - logical
                } else {
                    logical
                };
                assert_eq!(node.rect[0], x, "{direction:?} both={both} step={step}");
                let UiEvent::Wheel(mut scroll) = wheel(40.) else {
                    unreachable!()
                };
                scroll.delta_x = if direction == Direction::Ltr {
                    100.
                } else {
                    -100.
                };
                scroll.delta_y = 0.;
                source.handle_event(UiEvent::Wheel(scroll));
            }
        }
    }
}

#[test]
fn percentage_constraints_follow_the_resized_scrollport_on_each_axis() {
    struct Percent(Direction);
    impl HostView for Percent {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .direction(self.0)
                .width_percent(100.)
                .height_percent(100.)
                .scroll_x(true)
                .scroll_y(true)
                .children(|cx| {
                    column(cx)
                        .width(600.)
                        .height(500.)
                        .shrink(0.)
                        .children(|cx| {
                            column(cx)
                                .width(30.)
                                .height(20.)
                                .shrink(0.)
                                .sticky_percent(10.)
                                .sticky_inline_start_percent(25.)
                                .end();
                            column(cx).height(400.).shrink(0.).end();
                            row(cx).sticky_bottom_percent(20.).children(|cx| {
                                column(cx).width(450.).shrink(0.).end();
                                column(cx)
                                    .width(30.)
                                    .height(20.)
                                    .shrink(0.)
                                    .sticky_inline_end_percent(15.)
                                    .end();
                            });
                        });
                });
        }
    }
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut source = Source::new(Percent(direction));
        let mut text = TextContext::new();
        for (w, h) in [(200, 100), (320, 200)] {
            source.build_frame(&mut text, w, h);
            let (w, h) = (w as f32, h as f32);
            let nodes = source.placed_nodes();
            let head = nodes
                .iter()
                .find(|n| n.paint.sticky_insets.top().is_some())
                .unwrap();
            let foot = nodes
                .iter()
                .find(|n| n.paint.sticky_insets.inline_end().is_some())
                .unwrap();
            let reflect = |x| {
                if direction == Direction::Rtl {
                    w - x - 30.
                } else {
                    x
                }
            };
            for (node, x, y) in [
                (head, reflect(w * 0.25), h * 0.1),
                (foot, reflect(w * 0.85 - 30.), h * 0.8 - 20.),
            ] {
                assert!(
                    (node.rect[0] - x).abs() < 0.001 && (node.rect[1] - y).abs() < 0.001,
                    "{direction:?} at {w}×{h}: {:?}, expected ({x}, {y})",
                    node.rect
                );
            }
        }
    }
}

#[test]
fn pinned_boxes_retain_their_physical_margins_in_both_directions() {
    struct Margins(Direction);
    impl HostView for Margins {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(200.)
                .height(100.)
                .direction(self.0)
                .scroll_x(true)
                .scroll_y(true)
                .children(|cx| {
                    column(cx)
                        .width(600.)
                        .height(500.)
                        .shrink(0.)
                        .children(|cx| {
                            column(cx)
                                .width(30.)
                                .height(20.)
                                .margin_top(8.)
                                .margin_left(6.)
                                .margin_right(12.)
                                .sticky(5.)
                                .sticky_inline_start(10.)
                                .end();
                            column(cx).height(400.).shrink(0.).end();
                            row(cx).margin_bottom(7.).sticky_bottom(4.).children(|cx| {
                                column(cx).width(450.).shrink(0.).end();
                                column(cx)
                                    .width(30.)
                                    .height(20.)
                                    .margin_left(6.)
                                    .margin_right(12.)
                                    .sticky_inline_end(10.)
                                    .end();
                            });
                        });
                });
        }
    }
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut source = Source::new(Margins(direction));
        let mut text = TextContext::new();
        for step in 0..2 {
            source.build_frame(&mut text, 200, 100);
            let nodes = source.placed_nodes();
            let head = nodes
                .iter()
                .find(|n| n.paint.sticky_insets.top().is_some())
                .unwrap();
            let foot = nodes
                .iter()
                .find(|n| n.paint.sticky_insets.inline_end().is_some())
                .unwrap();
            let [head_x, foot_x] = if direction == Direction::Ltr {
                [16., 148.]
            } else {
                [148., 16.]
            };
            assert_eq!(
                [head.rect[0], head.rect[1]],
                [head_x, 13.],
                "{direction:?} step {step}"
            );
            assert_eq!(
                [foot.rect[0], foot.rect[1]],
                [foot_x, 69.],
                "{direction:?} step {step}"
            );
            let UiEvent::Wheel(mut scroll) = wheel(40.) else {
                unreachable!()
            };
            scroll.delta_x = if direction == Direction::Ltr {
                60.
            } else {
                -60.
            };
            source.handle_event(UiEvent::Wheel(scroll));
        }
    }
}

#[test]
fn sticky_push_follows_the_current_sticky_siblings_after_reprojection() {
    struct Sections {
        pin_next: bool,
    }
    impl HostView for Sections {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(300.).height(200.).scroll_y(true)
                + |cx| {
                    column(cx)
                        .height(24.)
                        .shrink(0.)
                        .sticky(0.)
                        .sticky_push(true)
                        + |cx| {
                            text(cx, "First");
                        };
                    column(cx).height(88.).shrink(0.).end();
                    let next = column(cx).height(24.).shrink(0.);
                    let next = if self.pin_next { next.sticky(0.) } else { next };
                    next + |cx| {
                        text(cx, "Next");
                    };
                    column(cx).height(600.).shrink(0.).end();
                };
        }
    }

    let mut source = Source::new(Sections { pin_next: true });
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (300, 200), 1.)
        .unwrap();
    let first_bottom = |source: &Source<Sections>| {
        let nodes = source.placed_nodes();
        let label = nodes
            .iter()
            .find(|node| node.paint.text.as_deref() == Some("First"))
            .unwrap();
        nodes
            .iter()
            .find(|node| Some(node.node_id) == label.parent_node_id)
            .unwrap()
            .rect[3]
    };
    for (pin_update, delta, bottom) in [
        (None, 92., 20.),
        (Some(false), 1., 24.),
        (Some(true), 1., 18.),
    ] {
        if let Some(pin_next) = pin_update {
            source.update(|view| view.pin_next = pin_next);
        }
        assert!(
            source
                .handle_event(wheel_events::scroll(
                    Point { x: 150., y: 100. },
                    [0., delta],
                    WheelDeltaMode::Pixel,
                ))
                .handled
        );
        source
            .render_frame(&mut scene, &mut text, (300, 200), 1.)
            .unwrap();
        assert_eq!(first_bottom(&source), bottom);
        if pin_update.is_none() {
            let visits = source.frame_diagnostics().backend.presentation_visits;
            assert!(visits > 0 && visits < source.placed_nodes().len());
        }
    }
}
