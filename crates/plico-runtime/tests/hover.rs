#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use plico::prelude::*;
use plico_renderer::{
    FrameSource, Point, PointerButton, PointerPhase, SemanticAction, SemanticRole, TextContext,
    UiEvent,
};
use plico_runtime::{HostView, Source};
#[derive(Default)]
struct Demo {
    hovered: bool,
    clicks: u32,
    clicked_hovered: bool,
    disabled: bool,
}
impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let response = button(cx)
            .text("Action")
            .width(160.)
            .height(40.)
            .disabled(self.disabled)
            .response();
        self.hovered = response.hovered();
        assert_eq!(response.hovered(), response.hovered());
        if response.clicked() {
            self.clicks += 1;
            self.clicked_hovered = response.hovered();
        }
        text!(cx, "Hovered: {}", response.hovered());
    }
}
fn pointer(phase: PointerPhase) -> UiEvent {
    pointer_at(phase, 20., 20.)
}

struct Overlap {
    disable_second: bool,
}

impl HostView for Overlap {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx)
            .width(260.)
            .height(90.)
            .position(Position::Relative)
            + |cx| {
                row(cx).absolute(0., 0.)
                    + |cx| {
                        button(cx).text("First").width(150.).height(40.);
                    };
                row(cx).absolute(80., 0.)
                    + |cx| {
                        button(cx)
                            .text("Second")
                            .width(150.)
                            .height(40.)
                            .disabled(self.disable_second);
                    };
                column(cx).absolute(0., 0.).width(260.).height(40.) + |_cx| {};
            };
    }
}

#[test]
fn translated_button_hit_respects_its_ancestor_clip() {
    struct Clipped(bool);
    impl HostView for Clipped {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(100)
                .height(70)
                .clip(self.0)
                .translate(45., 12.)
                + |cx| {
                    button(cx)
                        .text("Target")
                        .width(70)
                        .height(30)
                        .absolute(68., 10.)
                        .translate(5., 0.);
                };
        }
    }
    let mut source = Source::new(Clipped(true));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 300, 160);
    let visible = Point { x: 128., y: 34. };
    let overflow = Point { x: 150., y: 34. };
    let target = source.hit_test(visible).unwrap();
    assert!(source.hit_test(overflow).is_none());
    assert!(source.hit_test(Point { x: 113., y: 34. }).is_none());
    source.update(|view| view.0 = false);
    source.build_frame(&mut text, 300, 160);
    assert_eq!(source.hit_test(overflow), Some(target));
    source.update(|view| view.0 = true);
    source.build_frame(&mut text, 300, 160);
    assert!(source.hit_test(overflow).is_none());
    assert_eq!(source.hit_test(visible), Some(target));
}

#[test]
fn wide_sibling_hit_bounds_follow_controls_moving_between_cached_groups() {
    struct Wide(bool);
    impl HostView for Wide {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(200).height(1540)
                + |cx| {
                    for index in 0_u64..64 {
                        let (x, y) = match (index, self.0) {
                            (63, true) => (0., -1512.),
                            (46, true) => (210., -1080.),
                            _ => (0., 0.),
                        };
                        button(cx)
                            .text("Row")
                            .key(index)
                            .width(60)
                            .height(24)
                            .absolute(0., 24. * index as f32)
                            .translate(x, y)
                            .motion(Motion::None);
                    }
                };
        }
    }
    let mut source = Source::new(Wide(false));
    let mut text = TextContext::new();
    let point = Point { x: 20., y: 12. };
    let overflow = Point { x: 230., y: 36. };
    source.build_frame(&mut text, 300, 160);
    let first = source.hit_test(point).unwrap();
    assert!(source.hit_test(overflow).is_none());
    let builds = source.frame_diagnostics().hit_test.rebuilds;
    source.update(|view| view.0 = true);
    source.build_frame(&mut text, 300, 160);
    assert_ne!(source.hit_test(point).unwrap(), first);
    assert!(source.hit_test(overflow).is_some());
    assert_eq!(source.frame_diagnostics().hit_test.rebuilds, builds);
    source.update(|view| view.0 = false);
    source.build_frame(&mut text, 300, 160);
    assert_eq!(source.hit_test(point), Some(first));
    assert!(source.hit_test(overflow).is_none());
}

#[test]
fn moving_a_fixed_width_button_refreshes_hit_bounds_without_rebuilding_topology() {
    struct Moving {
        x: f32,
        shift: f32,
    }
    impl HostView for Moving {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(260).height(100).translate(self.shift, 0.)
                + |cx| {
                    button(cx)
                        .text("Target")
                        .width(60)
                        .height(30)
                        .absolute(self.x, 10.);
                    button(cx)
                        .text("Fixed")
                        .width(20)
                        .height(20)
                        .absolute(230., 60.);
                };
        }
    }
    let mut source = Source::new(Moving { x: 8., shift: 0. });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 300, 120);
    let old = Point { x: 20., y: 20. };
    let new = Point { x: 120., y: 20. };
    let node = source.hit_test(old).unwrap();
    assert!(source.hit_test(new).is_none());
    let rebuilds = source.frame_diagnostics().hit_test.rebuilds;
    source.update(|view| view.x = 108.);
    source.build_frame(&mut text, 300, 120);
    assert_eq!(source.frame_diagnostics().backend.flatten_patches, 1);
    let stats = source.frame_diagnostics().backend;
    assert_eq!(stats.presentation_visits, stats.flatten_visits);
    assert!(source.hit_test(old).is_none());
    assert_eq!(source.hit_test(new), Some(node));
    assert_eq!(source.frame_diagnostics().hit_test.rebuilds, rebuilds);

    let fixed = source.hit_test(Point { x: 235., y: 70. }).unwrap();
    source.update(|view| {
        view.x = 170.;
        view.shift = 16.;
    });
    source.build_frame(&mut text, 300, 120);
    assert!(source.hit_test(new).is_none());
    assert_eq!(source.hit_test(Point { x: 192., y: 20. }), Some(node));
    assert!(source.hit_test(Point { x: 235., y: 70. }).is_none());
    assert_eq!(source.hit_test(Point { x: 251., y: 70. }), Some(fixed));
    assert_eq!(source.frame_diagnostics().hit_test.rebuilds, rebuilds);
}

#[test]
fn hit_walk_checks_frontmost_interactive_sibling_first() {
    let mut source = Source::new(Overlap {
        disable_second: false,
    });
    let mut text = TextContext::new();
    let first = Point { x: 30., y: 20. };
    let second = Point { x: 200., y: 20. };
    let intersection = Point { x: 100., y: 20. };
    source.build_frame(&mut text, 300, 100);
    let first = source.hit_test(first).unwrap();
    let second = source.hit_test(second).unwrap();
    assert_ne!(first, second);
    assert_eq!(source.hit_test(intersection), Some(second));

    source.update(|view| view.disable_second = true);
    source.build_frame(&mut text, 300, 100);
    assert_eq!(source.hit_test(intersection), Some(first));
    assert_eq!(source.hit_test(Point { x: 250., y: 20. }), None);
}

fn pointer_at(phase: PointerPhase, x: f64, y: f64) -> UiEvent {
    pointer_events::event(
        phase,
        Point { x, y },
        matches!(phase, PointerPhase::Down | PointerPhase::Up).then_some(PointerButton::Primary),
        u32::from(phase == PointerPhase::Down),
        Modifiers::empty(),
    )
}

#[derive(Default)]
struct PointerField {
    fraction: Option<[f32; 2]>,
}
impl HostView for PointerField {
    fn show(&mut self, cx: &mut UiContext) {
        button_base(cx, "Field")
            .width(200.)
            .height(100.)
            .padding(0.)
            .children(|cx| {
                let fraction = cx.pointer_fraction();
                if cx.pressed() {
                    self.fraction = fraction;
                }
            });
    }
}

#[test]
fn composed_controls_receive_transformed_normalized_pointer_geometry() {
    let mut source = Source::new(PointerField::default());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 320, 180);
    let [x0, y0, x1, y1] = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Field", None)
        .unwrap()
        .bounds;
    let x = f64::from(x0 + (x1 - x0) * 0.25);
    let y = f64::from(y0 + (y1 - y0) * 0.75);
    source.handle_event(pointer_at(PointerPhase::Down, x, y));
    source.build_frame(&mut text, 320, 180);
    let [fx, fy] = source.view().fraction.expect("pressed pointer fraction");
    assert!((fx - 0.25).abs() < 0.01, "fx={fx}");
    assert!((fy - 0.75).abs() < 0.01, "fy={fy}");
}

struct ColorField {
    color: Color,
    changed: bool,
}
impl HostView for ColorField {
    fn show(&mut self, cx: &mut UiContext) {
        self.changed = color_picker(cx, &mut self.color);
    }
}

#[test]
fn color_picker_uses_the_shared_pointer_geometry_for_its_two_axis_field() {
    let mut source = Source::new(ColorField {
        color: Color::Literal(0xff0000),
        changed: false,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 320, 360);
    let [x0, y0, x1, y1] = source
        .semantics()
        .node_by_role(SemanticRole::Slider, "Saturation and brightness", None)
        .expect("two-axis color field exposes slider semantics")
        .bounds;
    source.handle_event(pointer_at(
        PointerPhase::Down,
        f64::from(x0 + x1) / 2.,
        f64::from(y0 + y1) / 2.,
    ));
    source.build_frame(&mut text, 320, 360);
    assert_eq!(source.view().color, Color::Literal(0x804040));
}
#[test]
fn pointer_hover_and_click_are_independent_borrow_free_response_values() {
    let mut source = Source::new(Demo::default());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 300, 200);
    assert!(!source.view().hovered);
    source.handle_event(pointer(PointerPhase::Enter));
    source.build_frame(&mut text, 300, 200);
    assert!(source.view().hovered);
    assert_eq!(source.view().clicks, 0);
    source.handle_event(pointer(PointerPhase::Down));
    let hit = source.frame_diagnostics().hit_test;
    assert!(hit.rebuilds > 0);
    assert!(
        hit.checks < source.placed_nodes().len(),
        "checks={}",
        hit.checks
    );
    assert!(hit.pruned > 0);
    source.handle_event(pointer(PointerPhase::Up));
    assert_eq!(source.frame_diagnostics().hit_test.rebuilds, hit.rebuilds);
    source.build_frame(&mut text, 300, 200);
    assert_eq!(source.view().clicks, 1);
    assert!(source.view().clicked_hovered);
    source.handle_event(pointer(PointerPhase::Leave));
    source.build_frame(&mut text, 300, 200);
    assert!(!source.view().hovered);
    let target = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Action", None)
        .unwrap()
        .id;
    source.handle_semantic_action(SemanticAction::Click { target });
    source.build_frame(&mut text, 300, 200);
    assert_eq!(source.view().clicks, 2);
    assert!(!source.view().clicked_hovered);
    source.update(|view| view.disabled = true);
    source.build_frame(&mut text, 300, 200);
    source.handle_event(pointer(PointerPhase::Move));
    source.build_frame(&mut text, 300, 200);
    assert!(!source.view().hovered);
    assert_eq!(source.view().clicks, 2);
}
