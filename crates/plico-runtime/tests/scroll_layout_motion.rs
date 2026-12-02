//! Scrolling and unrelated layout animation must be committed in the same frame.
use plico::VirtualClock;
use plico::prelude::*;
use plico_renderer::{FrameSource, Point, Scene, TextContext, UiEvent, WheelEvent};
use plico_runtime::{HostView, Source};
use std::time::Duration;

#[derive(Default)]
struct TouchDemo {
    both_axes: bool,
    elastic: bool,
    refresh: Option<bool>,
    refresh_requests: usize,
    short_content: bool,
    taps: usize,
    probe_press: bool,
    press_fraction: Option<[f32; 2]>,
    low: f64,
    high: f64,
    vertical_slider: bool,
    drag_area: bool,
    level: f64,
}

impl HostView for TouchDemo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let port = if self.both_axes {
            scroll_both(cx)
        } else {
            scroll(cx)
        };
        let port = port
            .width(200.)
            .height(200.)
            .scroll_overscroll(self.elastic);
        let port = if let Some(refreshing) = self.refresh {
            port.pull_to_refresh(refreshing)
        } else {
            port
        };
        let response = port.children(|cx| {
            self.taps += usize::from(button(cx).text("Action").width(100.).clicked());
            if self.probe_press {
                button_base(cx, "Probe")
                    .width(100.)
                    .height(40.)
                    .children(|cx| {
                        self.press_fraction = cx.pointer_press_fraction();
                    });
            }
            range_slider(cx, "Price", &mut self.low, &mut self.high, 0.0..=100.0).width(180.);
            if self.vertical_slider {
                slider(cx, "Level", &mut self.level, 0.0..=100.0)
                    .vertical(true)
                    .height(120.);
            }
            if self.drag_area {
                column(cx)
                    .height(60.)
                    .width(180.)
                    .shrink(0.)
                    .pointer_drag_axis(plico::SplitAxis::Horizontal)
                    .children(|cx| {
                        text(cx, "Pages");
                    });
            }
            if self.short_content {
                return;
            }
            if self.both_axes {
                column(cx)
                    .width(800.)
                    .height(900.)
                    .shrink(0.)
                    .children(|_| {});
            } else {
                scroll_horizontal(cx)
                    .width(180.)
                    .height(80.)
                    .shrink(0.)
                    .children(|cx| {
                        column(cx)
                            .width(800.)
                            .height(72.)
                            .shrink(0.)
                            .children(|_| {});
                    });
                column(cx).height(900.).shrink(0.).children(|_| {});
            }
        });
        if response.clicked() {
            self.refresh = Some(true);
            self.refresh_requests += 1;
        }
    }
}

type TouchTester = plico_runtime::testing::Tester<TouchDemo>;

fn touch(ui: &mut TouchTester, phase: plico_renderer::PointerPhase, position: Point) {
    use plico_renderer::{
        PointerButton, PointerEvent, PointerId, PointerPhase, PointerProperties, PointerType,
    };

    ui.dispatch_event(UiEvent::Pointer(PointerEvent {
        phase,
        position,
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
        modifiers: Default::default(),
        properties: PointerProperties {
            id: PointerId { lo: 1, hi: 1 },
            pointer_type: PointerType::Touch,
            primary: true,
            ..Default::default()
        },
    }))
    .unwrap();
}

fn offsets(ui: &TouchTester) -> [f32; 2] {
    std::array::from_fn(|axis| {
        ui.placed_nodes()
            .iter()
            .find(|node| node.scroll.range[axis] > 0.)
            .unwrap()
            .scroll
            .offset[axis]
    })
}

fn point_at(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn center(ui: &TouchTester, role: plico_renderer::SemanticRole, name: &str) -> Point {
    let [x0, y0, x1, y1] = ui.get_by_role(role, name).unwrap().bounds;
    point_at(f64::from((x0 + x1) / 2.), f64::from((y0 + y1) / 2.))
}

#[test]
fn touch_taps_activate_normally_and_a_two_axis_pan_cancels_the_press() {
    use plico_renderer::{PointerPhase::*, SemanticRole};

    let mut ui = TouchTester::new(
        TouchDemo {
            both_axes: true,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap();
    let point = center(&ui, SemanticRole::Button, "Action");
    touch(&mut ui, Down, point);
    assert!(ui.animation_deadline().is_some());
    ui.advance(Duration::from_millis(50)).unwrap();
    assert_eq!(ui.view().taps, 0);
    touch(&mut ui, Up, point);
    assert_eq!(ui.view().taps, 1);

    touch(&mut ui, Down, point);
    ui.advance(Duration::from_millis(100)).unwrap();
    assert_eq!(ui.view().taps, 1);
    let first = point_at(point.x - 10., point.y - 9.);
    touch(&mut ui, Move, first);
    assert_eq!(offsets(&ui), [0., 0.]);
    ui.advance(Duration::from_millis(20)).unwrap();
    let last = point_at(first.x - 30., first.y - 20.);
    touch(&mut ui, Move, last);
    assert_eq!(offsets(&ui), [30., 20.]);
    touch(&mut ui, Up, last);
    ui.advance(Duration::from_millis(30)).unwrap();
    let flung = offsets(&ui);
    assert!(flung[0] > 30. && flung[1] > 20.);
    touch(&mut ui, Down, point_at(170., 170.));
    touch(&mut ui, Up, point_at(170., 170.));
    ui.advance(Duration::from_millis(100)).unwrap();
    assert_eq!(offsets(&ui), flung);
    assert_eq!(ui.view().taps, 1);
}

#[test]
fn deferred_touch_keeps_its_landing_point_until_the_scrollport_claims_the_drag() {
    use plico_renderer::{PointerPhase::*, SemanticRole};

    let mut ui = TouchTester::new(
        TouchDemo {
            probe_press: true,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap();
    let [left, top, right, bottom] = ui
        .get_by_role(SemanticRole::Button, "Probe")
        .unwrap()
        .bounds;
    let p = point_at(
        f64::from(left + (right - left) * 0.25),
        f64::from(top + (bottom - top) * 0.75),
    );
    touch(&mut ui, Down, p);
    assert_eq!(ui.view().press_fraction, None);
    ui.advance(Duration::from_millis(120)).unwrap();
    let origin = ui.view().press_fraction.expect("delayed press");
    assert!((origin[0] - 0.25).abs() < 0.01 && (origin[1] - 0.75).abs() < 0.01);
    touch(&mut ui, Move, point_at(p.x, p.y - 2.));
    assert_eq!(ui.view().press_fraction, Some(origin));
    touch(&mut ui, Move, point_at(p.x, p.y - 25.));
    assert_eq!(ui.view().press_fraction, None);
    touch(&mut ui, Up, point_at(p.x, p.y - 25.));
}

#[test]
fn nested_scrollports_choose_the_matching_axis() {
    use plico_renderer::PointerPhase::*;

    let mut ui = TouchTester::new(TouchDemo::default(), 210, 210).unwrap();

    let inner = ui
        .placed_nodes()
        .iter()
        .find(|node| node.scroll.range[0] > 0.)
        .unwrap();
    let y = f64::from((inner.rect[1] + inner.rect[3]) / 2.);
    touch(&mut ui, Down, point_at(110., y));
    touch(&mut ui, Move, point_at(80., y - 3.));
    touch(&mut ui, Move, point_at(45., y - 10.));
    touch(&mut ui, Cancel, point_at(45., y - 10.));
    assert_eq!(offsets(&ui), [35., 0.]);

    touch(&mut ui, Down, point_at(110., y));
    touch(&mut ui, Move, point_at(107., y - 20.));
    touch(&mut ui, Move, point_at(99., y - 42.));
    touch(&mut ui, Cancel, point_at(99., y - 42.));
    assert_eq!(offsets(&ui), [35., 22.]);
}

#[test]
fn horizontal_range_slider_releases_vertical_motion_without_editing() {
    use plico_renderer::{PointerPhase::*, SemanticRole};

    let mut ui = TouchTester::new(
        TouchDemo {
            low: 20.,
            high: 80.,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap();
    let price = center(&ui, SemanticRole::Group, "Price");
    let start = point_at(price.x - 34., price.y);
    touch(&mut ui, Down, start);
    assert_eq!((ui.view().low, ui.view().high), (20., 80.));
    touch(&mut ui, Move, point_at(start.x + 6., start.y - 4.));
    touch(&mut ui, Move, point_at(start.x + 16., start.y - 25.));
    assert_eq!(offsets(&ui), [0., 0.]);
    touch(&mut ui, Move, point_at(start.x + 30., start.y - 55.));
    touch(&mut ui, Up, point_at(start.x + 30., start.y - 55.));
    assert_eq!(offsets(&ui), [0., 30.]);
    assert_eq!((ui.view().low, ui.view().high), (20., 80.));
}

#[test]
fn range_slider_tracks_each_frame_after_axis_is_chosen_and_still_accepts_a_tap() {
    use plico_renderer::{PointerPhase::*, SemanticRole};

    let mut ui = TouchTester::new(
        TouchDemo {
            low: 20.,
            high: 80.,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap();
    let price = center(&ui, SemanticRole::Group, "Price");
    let start = point_at(price.x - 39., price.y);
    touch(&mut ui, Down, start);
    touch(&mut ui, Move, point_at(start.x + 18., start.y));
    let first = ui.view().low;
    assert!(first > 20. && first < 50.);
    touch(&mut ui, Move, point_at(start.x + 52., start.y + 25.));
    let second = ui.view().low;
    assert!(second > first);
    touch(&mut ui, Up, point_at(start.x + 68., start.y + 30.));
    assert!(ui.view().low > second);
    assert_eq!(ui.view().high, 80.);
    assert_eq!(offsets(&ui), [0., 0.]);

    let tap = point_at(price.x + 65., price.y);
    touch(&mut ui, Down, tap);
    assert_eq!(ui.view().high, 80.);
    touch(&mut ui, Up, tap);
    assert!(ui.view().high > 80.);
}

#[test]
fn vertical_slider_releases_horizontal_motion_to_the_scrollport() {
    use plico_renderer::{PointerPhase::*, SemanticRole};

    let mut ui = TouchTester::new(
        TouchDemo {
            both_axes: true,
            vertical_slider: true,
            level: 25.,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap();
    let level = center(&ui, SemanticRole::Slider, "Level");
    touch(&mut ui, Down, level);
    touch(&mut ui, Move, point_at(level.x - 16., level.y));
    touch(&mut ui, Move, point_at(level.x - 52., level.y));
    touch(&mut ui, Cancel, point_at(level.x - 52., level.y));
    assert_eq!(offsets(&ui), [36., 0.]);
    assert_eq!(ui.view().level, 25.);
}

fn elastic_demo() -> TouchTester {
    TouchTester::new(
        TouchDemo {
            both_axes: true,
            elastic: true,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap()
}

#[test]
fn pull_stretches_only_the_content_and_springs_back_to_the_bound() {
    use plico_renderer::{PointerPhase::*, SemanticRole};

    let mut ui = elastic_demo();
    let initial = center(&ui, SemanticRole::Button, "Action");
    touch(&mut ui, Down, point_at(100., 70.));
    touch(&mut ui, Move, point_at(100., 83.));
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, initial.y);
    touch(&mut ui, Move, point_at(100., 133.));
    let stretched = center(&ui, SemanticRole::Button, "Action").y - initial.y;
    assert!((stretched - 24.18).abs() < 0.03);
    assert_eq!(offsets(&ui), [0., 0.]);
    ui.advance(Duration::from_millis(200)).unwrap();
    touch(&mut ui, Up, point_at(100., 133.));
    assert_eq!(
        center(&ui, SemanticRole::Button, "Action").y,
        initial.y + stretched
    );
    ui.advance(Duration::from_millis(100)).unwrap();
    let bouncing = center(&ui, SemanticRole::Button, "Action").y;
    assert!(bouncing > initial.y && bouncing < initial.y + stretched);

    touch(&mut ui, Down, point_at(100., 100.));
    ui.advance(Duration::from_millis(150)).unwrap();
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, bouncing);
    touch(&mut ui, Move, point_at(100., 90.));
    touch(&mut ui, Move, point_at(100., 55.));
    assert!(
        offsets(&ui)[1] > 0.,
        "motion uses up the stretch before scrolling"
    );
    touch(&mut ui, Cancel, point_at(100., 55.));
    assert_eq!(ui.view().taps, 0);
}

#[test]
fn touch_fling_can_bounce_at_an_edge_and_reduced_motion_clamps_immediately() {
    use plico_renderer::{PointerPhase::*, SemanticRole, WindowMetrics};

    let mut ui = elastic_demo();
    let initial = center(&ui, SemanticRole::Button, "Action");
    ui.dispatch_event(UiEvent::Wheel(WheelEvent {
        position: point_at(100., 150.),
        delta_x: 0.,
        delta_y: 29.,
        delta_mode: plico_renderer::WheelDeltaMode::Pixel,
        phase: plico_renderer::GesturePhase::Changed,
        modifiers: Default::default(),
    }))
    .unwrap();
    touch(&mut ui, Down, point_at(100., 130.));
    ui.advance(Duration::from_millis(10)).unwrap();
    touch(&mut ui, Move, point_at(100., 145.));
    ui.advance(Duration::from_millis(10)).unwrap();
    touch(&mut ui, Move, point_at(100., 157.));
    ui.advance(Duration::from_millis(10)).unwrap();
    touch(&mut ui, Up, point_at(100., 162.));
    for _ in 0..4 {
        ui.advance(Duration::from_millis(16)).unwrap();
    }
    assert_eq!(offsets(&ui), [0., 0.]);
    assert!(center(&ui, SemanticRole::Button, "Action").y > initial.y);
    ui.dispatch_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..Default::default()
    }))
    .unwrap();
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, initial.y);
    touch(&mut ui, Down, point_at(100., 100.));
    touch(&mut ui, Move, point_at(100., 115.));
    touch(&mut ui, Move, point_at(100., 145.));
    touch(&mut ui, Cancel, point_at(100., 145.));
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, initial.y);
}

#[test]
fn pull_to_refresh_on_short_content_fires_once_holds_and_retracts() {
    use plico_renderer::{PointerPhase::*, SemanticRole};

    let mut ui = TouchTester::new(
        TouchDemo {
            refresh: Some(false),
            short_content: true,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap();
    let initial = center(&ui, SemanticRole::Button, "Action").y;
    let pull = |ui: &mut TouchTester, end: f64, phase| {
        touch(ui, Down, point_at(150., 20.));
        touch(ui, Move, point_at(150., 35.));
        touch(ui, Move, point_at(150., end));
        touch(ui, phase, point_at(150., end));
    };
    pull(&mut ui, 90., Up);
    ui.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(ui.view().refresh_requests, 0);
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, initial);
    pull(&mut ui, 205., Cancel);
    ui.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(ui.view().refresh_requests, 0);
    pull(&mut ui, 205., Up);
    assert_eq!(ui.view().refresh_requests, 1);
    ui.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, initial + 60.);
    assert!(ui.placed_nodes().iter().all(|n| n.scroll.offset[1] == 0.));
    assert!(ui.animation_deadline().is_some());
    let scene = ui.scene_snapshot().unwrap();
    ui.advance(Duration::from_millis(250)).unwrap();
    assert_ne!(ui.scene_snapshot().unwrap().commands, scene.commands);
    pull(&mut ui, 205., Up);
    assert_eq!(ui.view().refresh_requests, 1);

    ui.update_view(|view| view.refresh = Some(false)).unwrap();
    ui.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, initial);
    pull(&mut ui, 205., Up);
    assert_eq!(ui.view().refresh_requests, 2);
}

#[test]
fn programmatic_refresh_with_reduced_motion_uses_a_static_indicator() {
    use plico_renderer::{SemanticRole, WindowMetrics};

    let mut ui = TouchTester::new(
        TouchDemo {
            refresh: Some(false),
            short_content: true,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap();
    let initial = center(&ui, SemanticRole::Button, "Action").y;
    ui.dispatch_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..Default::default()
    }))
    .unwrap();
    ui.update_view(|view| view.refresh = Some(true)).unwrap();
    ui.advance(Duration::from_millis(10)).unwrap();
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, initial + 60.);
    let scene = ui.scene_snapshot().unwrap().commands;
    ui.advance(Duration::from_millis(250)).unwrap();
    assert_eq!(scene, ui.scene_snapshot().unwrap().commands);
    assert_eq!(ui.view().refresh_requests, 0);
    ui.update_view(|view| view.refresh = Some(false)).unwrap();
    ui.advance(Duration::from_millis(10)).unwrap();
    assert_eq!(center(&ui, SemanticRole::Button, "Action").y, initial);
}

struct Demo {
    height: f32,
    host_motion: bool,
    shows: usize,
}
impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        self.shows += 1;
        row(cx).width(400.).height(200.).children(|cx| {
            column(cx)
                .width(200.)
                .height(200.)
                .scroll_y(true)
                .children(|cx| {
                    column(cx)
                        .width(200.)
                        .height(1000.)
                        .shrink(0.)
                        .background(Color::Panel)
                        .children(|_| {});
                });
            let panel = column(cx)
                .width(100.)
                .height(self.height)
                .background(Color::Accent);
            let panel = if self.host_motion {
                panel.motion(Motion::Smooth)
            } else {
                panel
            };
            panel.children(|_| {});
        });
    }
}

#[test]
fn smooth_scroll_advances_during_unrelated_layout_changes() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Demo {
            height: 20.,
            host_motion: false,
            shows: 0,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (400, 200), 1.)
        .unwrap();
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 50., y: 50. },
                delta_x: 0.,
                delta_y: 120.,
                delta_mode: plico_renderer::WheelDeltaMode::Line,
                phase: plico_renderer::GesturePhase::Changed,
                modifiers: Default::default(),
            }))
            .handled
    );
    let mut previous = 0.;
    for step in 1..=10 {
        clock.advance(Duration::from_millis(16)).unwrap();
        source.update(|view| view.height = 20. + step as f32);
        source
            .render_frame(&mut scene, &mut text, (400, 200), 1.)
            .unwrap();
        let port = source
            .placed_nodes()
            .iter()
            .find(|node| node.scroll.scrollable[1])
            .unwrap();
        assert!(
            port.scroll.offset[1] > previous,
            "scroll froze at step {step}: {}",
            port.scroll.offset[1]
        );
        let content = source
            .placed_nodes()
            .iter()
            .find(|node| node.rect[3] - node.rect[1] > 900.)
            .unwrap();
        assert!((content.rect[1] - port.rect[1] + port.scroll.offset[1]).abs() < 0.01);
        previous = port.scroll.offset[1];
    }
    assert!((previous - 120.).abs() < 0.01);
}

#[test]
fn host_layout_animation_and_scroll_share_clock_without_redeclaring_each_frame() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Demo {
            height: 20.,
            host_motion: true,
            shows: 0,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (400, 200), 1.)
        .unwrap();
    source.update(|view| view.height = 100.);
    source
        .render_frame(&mut scene, &mut text, (400, 200), 1.)
        .unwrap();
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 50., y: 50. },
                delta_x: 0.,
                delta_y: 120.,
                delta_mode: plico_renderer::WheelDeltaMode::Line,
                phase: plico_renderer::GesturePhase::Changed,
                modifiers: Default::default(),
            }))
            .handled
    );
    let shows = source.view().shows;
    let mut previous = 0.;
    for step in 1..=10 {
        clock.advance(Duration::from_millis(16)).unwrap();
        source
            .render_frame(&mut scene, &mut text, (400, 200), 1.)
            .unwrap();
        assert_eq!(
            source.view().shows,
            shows,
            "host animation should retain declarations"
        );
        if step == 1 {
            assert_eq!(
                source.frame_diagnostics().backend.layout_runs,
                1,
                "the regression must include an actual layout animation"
            );
        }
        let port = source
            .placed_nodes()
            .iter()
            .find(|node| node.scroll.scrollable[1])
            .unwrap();
        assert!(
            port.scroll.offset[1] > previous,
            "host motion froze scroll at step {step}"
        );
        previous = port.scroll.offset[1];
    }
    assert!((previous - 120.).abs() < 0.01);
}

#[test]
fn horizontal_drag_surface_yields_to_vertical_scroll_after_touch_slop() {
    use plico_renderer::{PointerPhase::*, SemanticRole};
    let mut ui = TouchTester::new(
        TouchDemo {
            drag_area: true,
            both_axes: true,
            ..Default::default()
        },
        210,
        210,
    )
    .unwrap();
    let start = center(&ui, SemanticRole::Label, "Pages");
    touch(&mut ui, Down, start);
    touch(&mut ui, Move, point_at(start.x + 1., start.y - 15.));
    touch(&mut ui, Move, point_at(start.x + 1., start.y - 40.));
    touch(&mut ui, Up, point_at(start.x + 1., start.y - 40.));
    assert_eq!(offsets(&ui)[1], 25.);
}
