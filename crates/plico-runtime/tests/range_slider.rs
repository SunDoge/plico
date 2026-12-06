//! Pointer and keyboard editing of sliders and the dual-thumb range control.
#[path = "../../../tests/support/key.rs"]
mod key_events;
#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use plico::prelude::*;
use plico_renderer::{
    FrameSource, Modifiers, Point, PointerButton, PointerPhase, SemanticAction, SemanticRole,
    TextContext, UiEvent,
};
use plico_runtime::{HostView, Source};

#[derive(Default)]
struct Demo {
    low: f64,
    high: f64,
}

impl HostView for Demo {
    fn show(&mut self, cx: &mut UiContext) {
        range_slider(cx, "Price", &mut self.low, &mut self.high, 0.0..=100.0);
    }
}

fn pointer(phase: PointerPhase, x: f64, y: f64) -> UiEvent {
    pointer_events::event(
        phase,
        Point { x, y },
        matches!(phase, PointerPhase::Down | PointerPhase::Up).then_some(PointerButton::Primary),
        u32::from(phase == PointerPhase::Down),
        Modifiers::empty(),
    )
}

fn key(value: &str) -> UiEvent {
    key_events::press(value, Modifiers::empty())
}

fn bounds(source: &Source<Demo>) -> [f32; 4] {
    source
        .semantics()
        .node_by_role(SemanticRole::Group, "Price", None)
        .expect("the range slider exposes a named group")
        .bounds
}

fn click(source: &mut Source<Demo>, text: &mut TextContext, fraction: f64) {
    let [x0, y0, x1, y1] = bounds(source);
    let x = f64::from(x0) + f64::from(x1 - x0) * fraction;
    let y = f64::from(y0 + y1) / 2.;
    source.handle_event(pointer(PointerPhase::Down, x, y));
    source.handle_event(pointer(PointerPhase::Up, x, y));
    source.build_frame(text, 400, 100);
}

#[test]
fn a_held_scrubber_keeps_its_value_across_playhead_updates() {
    struct Scrubber {
        playhead: f64,
        response: SliderResponse,
        seeks: Vec<f64>,
    }

    impl HostView for Scrubber {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            let mut shown = self.playhead;
            self.response = slider(cx, "Playhead", &mut shown, 0.0..=100.)
                .step(1.)
                .retain_value_while_pressed()
                .response();
            if self.response.changed() {
                self.seeks.push(self.response.value());
            }
        }
    }

    let mut source = Source::new(Scrubber {
        playhead: 20.,
        response: SliderResponse::default(),
        seeks: Vec::new(),
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 100);
    let [x0, y0, x1, y1] = source
        .semantics()
        .node_by_role(SemanticRole::Slider, "Playhead", None)
        .unwrap()
        .bounds;
    let x = |fraction: f64| f64::from(x0) + f64::from(x1 - x0) * fraction;
    let y = f64::from(y0 + y1) / 2.;
    source.handle_event(pointer(PointerPhase::Down, x(0.2), y));
    source.handle_event(pointer(PointerPhase::Move, x(0.75), y));
    source.build_frame(&mut text, 400, 100);
    let held = source.view().response;
    assert!(held.pressed());
    assert!(held.value() > 65.);
    assert_eq!(source.view().seeks, [held.value()]);

    for playhead in [21., 22., 23.] {
        source.update(|view| view.playhead = playhead);
        if playhead == 22. {
            source.handle_event(pointer(PointerPhase::Move, x(0.75), y));
        }
        source.build_frame(&mut text, 400, 100);
        let response = source.view().response;
        assert!(response.pressed());
        assert_eq!(response.value(), held.value());
        assert_eq!(source.view().seeks, [held.value()]);
    }

    source.handle_event(pointer(PointerPhase::Cancel, x(0.75), y));
    source.build_frame(&mut text, 400, 100);
    assert!(!source.view().response.pressed());
    assert_eq!(source.view().response.value(), 23.);
    assert_eq!(source.view().seeks, [held.value()]);

    source.handle_event(key("ArrowRight"));
    source.build_frame(&mut text, 400, 100);
    assert_eq!(source.view().seeks, [held.value(), 24.]);

    source.handle_event(pointer(PointerPhase::Down, x(0.3), y));
    source.build_frame(&mut text, 400, 100);
    let before_release = source.view().seeks.len();
    source.handle_event(pointer(PointerPhase::Up, x(0.6), y));
    source.build_frame(&mut text, 400, 100);
    assert!(!source.view().response.pressed());
    assert_eq!(source.view().seeks.len(), before_release + 1);
    assert!((55. ..=65.).contains(source.view().seeks.last().unwrap()));
    source.update(|view| view.playhead = 64.);
    source.build_frame(&mut text, 400, 100);
    assert_eq!(source.view().response.value(), 64.);
}

#[test]
fn pressing_picks_the_nearer_thumb_and_keys_move_it() {
    let mut source = Source::new(Demo {
        low: 20.,
        high: 80.,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 100);
    assert_eq!((source.view().low, source.view().high), (20., 80.));
    let semantics = source.semantics();
    let group = semantics
        .node_by_role(SemanticRole::Group, "Price", None)
        .unwrap();
    let group_id = group.id;
    assert_eq!(group.numeric_value, None);
    assert_eq!(group.numeric_value_step, None);
    let minimum = semantics
        .node_by_role(SemanticRole::Slider, "Price minimum", None)
        .unwrap();
    let maximum = semantics
        .node_by_role(SemanticRole::Slider, "Price maximum", None)
        .unwrap();
    assert_eq!(minimum.numeric_value, Some(20.));
    assert_eq!(maximum.numeric_value, Some(80.));
    assert_eq!(minimum.numeric_value_step, Some(1.));
    assert_eq!(maximum.numeric_value_step, Some(1.));
    assert!(minimum.bounds[2] <= maximum.bounds[0]);
    assert!(minimum.bounds[2] - minimum.bounds[0] < group.bounds[2] - group.bounds[0]);
    assert!(maximum.bounds[2] - maximum.bounds[0] < group.bounds[2] - group.bounds[0]);
    assert_eq!(
        (minimum.min_numeric_value, minimum.max_numeric_value),
        (Some(0.), Some(100.))
    );
    assert_eq!(
        (maximum.min_numeric_value, maximum.max_numeric_value),
        (Some(0.), Some(100.))
    );
    assert!(!source.handle_semantic_action(SemanticAction::Focus { target: group_id }));

    click(&mut source, &mut text, 0.9);
    assert!(
        (source.view().high - 90.).abs() <= 5.0,
        "high={}",
        source.view().high
    );
    assert!((source.view().low - 20.).abs() < 1e-9);

    let before = source.view().high;
    source.handle_event(key("ArrowLeft"));
    source.build_frame(&mut text, 400, 100);
    assert!((source.view().high - (before - 1.)).abs() < 1e-9);

    let minimum = source
        .semantics()
        .node_by_role(SemanticRole::Slider, "Price minimum", None)
        .unwrap()
        .id;
    source.handle_semantic_action(SemanticAction::Focus { target: minimum });
    source.handle_event(key("ArrowRight"));
    source.build_frame(&mut text, 400, 100);
    assert_eq!(source.view().low, 21.);

    source.handle_event(key("Tab"));
    source.handle_event(key("ArrowLeft"));
    source.build_frame(&mut text, 400, 100);
    assert_eq!(
        source.view().high,
        before - 2.,
        "Tab reaches the maximum thumb"
    );

    click(&mut source, &mut text, 0.1);
    assert!(
        (source.view().low - 10.).abs() <= 5.0,
        "low={}",
        source.view().low
    );
    assert_eq!(source.view().high, before - 2.);

    let maximum = source
        .semantics()
        .node_by_role(SemanticRole::Slider, "Price maximum", None)
        .unwrap()
        .id;
    assert!(
        source.handle_semantic_action(SemanticAction::SetNumericValue {
            target: maximum,
            value: 95.,
        })
    );
    source.build_frame(&mut text, 400, 100);
    assert_eq!(source.view().high, 95.);
}

#[test]
fn keyboard_thumb_selection_is_local_to_each_slider() {
    struct Pair {
        a: Demo,
        b: Demo,
    }
    impl HostView for Pair {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).children(|cx| {
                range_slider(cx, "Price", &mut self.a.low, &mut self.a.high, 0.0..=100.0);
                range_slider(cx, "Other", &mut self.b.low, &mut self.b.high, 0.0..=100.0);
            });
        }
    }
    let mut source = Source::new(Pair {
        a: Demo {
            low: 20.,
            high: 80.,
        },
        b: Demo {
            low: 30.,
            high: 70.,
        },
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 160);
    let snapshot = source.semantics();
    let first = snapshot
        .node_by_role(SemanticRole::Group, "Price", None)
        .unwrap();
    let [x0, y0, x1, y1] = first.bounds;
    let other = snapshot
        .node_by_role(SemanticRole::Slider, "Other minimum", None)
        .unwrap()
        .id;
    let x = f64::from(x0 + (x1 - x0) * 0.9);
    let y = f64::from(y0 + y1) / 2.;
    source.handle_event(pointer(PointerPhase::Down, x, y));
    source.handle_event(pointer(PointerPhase::Up, x, y));
    source.build_frame(&mut text, 400, 160);
    source.handle_semantic_action(SemanticAction::Focus { target: other });
    source.handle_event(key("ArrowRight"));
    source.build_frame(&mut text, 400, 160);
    assert_eq!((source.view().b.low, source.view().b.high), (31., 70.));
}

#[test]
fn unstyled_range_keeps_two_focusable_numeric_thumbs() {
    struct Bare(Demo);
    impl HostView for Bare {
        fn show(&mut self, cx: &mut UiContext) {
            let _ =
                range_slider(cx, "Bare", &mut self.0.low, &mut self.0.high, 0.0..=100.0).unstyled();
        }
    }

    let mut source = Source::new(Bare(Demo {
        low: 25.,
        high: 75.,
    }));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 100);
    let minimum = source
        .semantics()
        .node_by_role(SemanticRole::Slider, "Bare minimum", None)
        .unwrap()
        .id;
    source.handle_semantic_action(SemanticAction::Focus { target: minimum });
    source.handle_event(key("ArrowRight"));
    source.build_frame(&mut text, 400, 100);
    assert_eq!((source.view().0.low, source.view().0.high), (26., 75.));
    assert!(
        source
            .semantics()
            .node_by_role(SemanticRole::Slider, "Bare maximum", None)
            .is_some()
    );
}

#[test]
fn compact_vertical_range_thumb_centers_select_the_displayed_values() {
    struct Vertical(Demo);
    impl HostView for Vertical {
        fn show(&mut self, cx: &mut UiContext) {
            range_slider(cx, "Price", &mut self.0.low, &mut self.0.high, 0.0..=100.0)
                .vertical(true)
                .step(1.);
        }
        fn theme(&self) -> Theme {
            Theme {
                metrics: Metrics::compact(),
                ..Theme::light()
            }
        }
    }
    let mut source = Source::new(Vertical(Demo {
        low: 20.,
        high: 80.,
    }));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 120, 240);
    let tree = source.semantics();
    let min = tree
        .node_by_role(SemanticRole::Slider, "Price minimum", None)
        .unwrap();
    let max = tree
        .node_by_role(SemanticRole::Slider, "Price maximum", None)
        .unwrap();
    assert!(
        max.bounds[3] < min.bounds[1],
        "the higher value is above the lower one"
    );
    for (thumb, expected) in [(max, (20., 81.)), (min, (21., 81.))] {
        let [x0, y0, x1, y1] = thumb.bounds;
        let (x, y) = (f64::from(x0 + x1) / 2., f64::from(y0 + y1) / 2.);
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            source.handle_event(pointer(phase, x, y));
        }
        source.handle_event(key("ArrowUp"));
        source.build_frame(&mut text, 120, 240);
        assert_eq!(source.semantics().focus, Some(thumb.id));
        assert_eq!((source.view().0.low, source.view().0.high), expected);
    }
}

#[test]
fn rtl_slider_knobs_clicks_and_direction_keys_agree() {
    struct Rtl {
        range: Demo,
        level: f64,
    }
    impl HostView for Rtl {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).direction(Direction::Rtl).children(|cx| {
                slider(cx, "Level", &mut self.level, 0.0..=100.0)
                    .width(200.)
                    .step(1.);
                range_slider(
                    cx,
                    "Price",
                    &mut self.range.low,
                    &mut self.range.high,
                    0.0..=100.0,
                )
                .width(200.)
                .step(1.);
            });
        }
    }
    let mut source = Source::new(Rtl {
        range: Demo {
            low: 20.,
            high: 80.,
        },
        level: 30.,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 240, 120);
    let tree = source.semantics();
    let minimum = tree
        .node_by_role(SemanticRole::Slider, "Price minimum", None)
        .unwrap();
    let maximum = tree
        .node_by_role(SemanticRole::Slider, "Price maximum", None)
        .unwrap();
    let level = tree
        .node_by_role(SemanticRole::Slider, "Level", None)
        .unwrap();
    let [x0, y0, x1, y1] = level.bounds;
    assert!(maximum.bounds[2] < minimum.bounds[0]);
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        source.handle_event(pointer(
            phase,
            f64::from(x0 + (x1 - x0) * 0.25),
            f64::from((y0 + y1) / 2.),
        ));
    }
    source.build_frame(&mut text, 240, 120);
    let level = source.view().level;
    assert!(level > 50.);
    source.handle_event(key("ArrowRight"));
    source.build_frame(&mut text, 240, 120);
    assert_eq!(source.view().level, level - 1.);

    let [x0, y0, x1, y1] = maximum.bounds;
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        source.handle_event(pointer(
            phase,
            f64::from((x0 + x1) / 2.),
            f64::from((y0 + y1) / 2.),
        ));
    }
    source.handle_event(key("ArrowLeft"));
    source.build_frame(&mut text, 240, 120);
    assert_eq!(source.semantics().focus, Some(maximum.id));
    assert_eq!(
        (source.view().range.low, source.view().range.high),
        (20., 81.)
    );
}

#[test]
fn step_slider_ticks_and_reachable_values_follow_the_same_step_setting() {
    use plico_renderer::{PaintCommand, PrimitiveShape};
    struct Stepped {
        value: f64,
        max: f64,
        step: f64,
    }
    impl HostView for Stepped {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            step_slider(cx, "Quality", &mut self.value, 0.0..=self.max, self.step).width(220.);
        }
    }
    let mut source = Source::new(Stepped {
        value: 0.,
        max: 0.3,
        step: 0.1,
    });
    let mut text = TextContext::new();
    source.set_reduced_motion(true);
    for (max, step, reachable, count) in [
        (0.3, 0.1, 0.3, 4),
        (0.2999999, 0.1, 0.2, 3),
        (0.25, 0.1, 0.2, 3),
        (10., 4., 8., 3),
        (60., 1., 60., 61),
        (61., 1., 61., 0),
    ] {
        source.update(|v| {
            v.max = max;
            v.step = step;
            v.value = 0.;
        });
        let nodes = source.build_frame(&mut text, 300, 100);
        let face = nodes.iter().find_map(|n| n.paint.widget.as_ref()).unwrap();
        let ticks: Vec<_> = face
            .commands
            .iter()
            .filter_map(|cmd| {
                if let PaintCommand::Fill { shape, .. } = cmd
                    && let Some(PrimitiveShape::Rect(rect)) = shape.primitive()
                    && rect.width() == 1.
                    && rect.height() == 6.
                {
                    Some(rect)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(ticks.len(), count);
        if count > 0 {
            assert_eq!(ticks[0].x0, 9.5);
            assert_eq!(ticks[count - 1].x0, 209.5);
        }
        let tree = source.semantics();
        let quality = tree
            .node_by_role(SemanticRole::Slider, "Quality", None)
            .unwrap();
        let [_, y0, x1, y1] = quality.bounds;
        assert_eq!(y1 - y0, if count > 0 { 28. } else { 20. });
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            source.handle_event(pointer(phase, f64::from(x1 - 1.), f64::from(y0 + 10.)));
        }
        source.build_frame(&mut text, 300, 100);
        assert_eq!(source.view().value, reachable);
        source.handle_event(key("Home"));
        source.handle_event(key("End"));
        source.build_frame(&mut text, 300, 100);
        assert_eq!(source.view().value, reachable);
        source.handle_event(key("Home"));
        source.build_frame(&mut text, 300, 100);
        assert_eq!(source.view().value, 0.);
        source.handle_event(key("PageUp"));
        source.build_frame(&mut text, 300, 100);
        let expected_page = ((max / 10.).max(step) / step).round() * step;
        assert_eq!(source.view().value, expected_page);
        assert!(
            source.handle_semantic_action(SemanticAction::SetNumericValue {
                target: quality.id,
                value: max
            })
        );
        source.build_frame(&mut text, 300, 100);
        assert_eq!(source.view().value, reachable);
    }
}

#[test]
fn slider_thumbs_are_not_clipped_to_the_control_frame_at_endpoints() {
    struct Endpoints(f64);
    impl HostView for Endpoints {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).padding(16).children(|cx| {
                slider(cx, "Volume", &mut self.0, 0.0..=100.0).width(220.);
            });
        }
    }

    for value in [0., 100.] {
        let mut source = Source::new(Endpoints(value));
        let mut text = TextContext::new();
        let mut scene = plico_renderer::Scene::new();
        source
            .render_frame(&mut scene, &mut text, (280, 100), 1.)
            .unwrap();

        assert!(
            !scene
                .commands
                .iter()
                .any(|command| matches!(command, plico_renderer::PaintCommand::PushClip { .. })),
            "the rounded slider box must not clip its painted thumb at {value}"
        );
    }
}
