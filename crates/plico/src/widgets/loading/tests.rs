use super::*;
use crate::{
    Changes, Engine, FrameTime,
    drawing::{DrawingCommand, PathPaint},
};
use kurbo::{PathEl, Shape};

fn geometry(list: &Drawing) -> Vec<f64> {
    let mut points = Vec::new();
    for cmd in list.commands() {
        match cmd {
            DrawingCommand::Path(path, paint) => {
                for el in path.elements() {
                    match *el {
                        PathEl::MoveTo(p) | PathEl::LineTo(p) => points.extend([p.x, p.y]),
                        PathEl::QuadTo(a, b) => points.extend([a.x, a.y, b.x, b.y]),
                        PathEl::CurveTo(a, b, c) => points.extend([a.x, a.y, b.x, b.y, c.x, c.y]),
                        PathEl::ClosePath => {}
                    }
                }
                match paint {
                    PathPaint::Fill { opacity, .. } => points.push(f64::from(*opacity)),
                    PathPaint::TransformedFill {
                        transform, opacity, ..
                    } => {
                        points.extend(transform.as_coeffs());
                        points.push(f64::from(*opacity));
                    }
                    PathPaint::Stroke { width, .. } => points.push(*width),
                    PathPaint::Conic { angle, center, .. } => {
                        points.extend([*angle, center.x, center.y])
                    }
                }
            }
            DrawingCommand::RoundedFill(rect, _, opacity) => {
                let r = rect.bounding_box();
                points.extend([
                    r.x0,
                    r.y0,
                    r.x1,
                    r.y1,
                    rect.radii().top_left,
                    f64::from(*opacity),
                ]);
            }
            DrawingCommand::RoundedStroke {
                rect,
                opacity,
                width,
                ..
            } => {
                let r = rect.bounding_box();
                points.extend([
                    r.x0,
                    r.y0,
                    r.x1,
                    r.y1,
                    rect.radii().top_left,
                    f64::from(*opacity),
                    *width,
                ]);
            }
            DrawingCommand::PushTransform(transform) => points.extend(transform.as_coeffs()),
            DrawingCommand::ArcStroke {
                arc,
                opacity,
                width,
                ..
            } => {
                points.extend([
                    arc.center.x,
                    arc.center.y,
                    arc.radii.x,
                    arc.radii.y,
                    arc.start_angle,
                    arc.sweep_angle,
                    arc.x_rotation,
                    *width,
                    f64::from(*opacity),
                ]);
            }
            DrawingCommand::PopTransform => {}
            _ => panic!("unexpected clip"),
        }
    }
    points
}

#[test]
fn every_indicator_has_ink_a_distinct_rest_pose_and_a_two_cycle_period() {
    let options = LoadingOptions {
        duration: Duration::from_secs(1),
        ..Default::default()
    };
    assert_eq!(LoadingKind::ALL.len(), 29);
    for kind in LoadingKind::ALL {
        let pose = |ms, still| {
            kind.drawing(
                40. * kind.aspect(),
                40.,
                Duration::from_millis(ms),
                still,
                options,
            )
        };
        assert!(!pose(0, true).commands().is_empty(), "{kind:?}");
        assert_eq!(
            pose(0, true),
            pose(375, true),
            "{kind:?} moved with reduced motion"
        );
        assert_ne!(pose(0, false), pose(375, false), "{kind:?} stayed still");
        let a = geometry(&pose(375, false));
        let b = geometry(&pose(2375, false));
        assert_eq!(
            a.len(),
            b.len(),
            "{kind:?} geometry length changed after two cycles"
        );
        assert!(
            a.iter().zip(b).all(|(&a, b)| (a - b).abs() < 1e-7),
            "{kind:?} failed to repeat"
        );
    }
}

#[test]
fn actual_widget_holds_and_resumes_and_stops_requesting_frames_at_rest() {
    let mut engine = Engine::default();
    let mut frame = |ms, paused, reduce_motion| {
        engine.set_time(FrameTime {
            now: Duration::from_millis(ms),
            ..Default::default()
        });
        engine.set_display_preferences(crate::DisplayPreferences {
            reduce_motion,
            ..Default::default()
        });
        engine
            .frame_declarations(|cx| {
                loading_indicator(
                    cx,
                    LoadingKind::Morph,
                    "Working",
                    LoadingOptions {
                        paused,
                        duration: Duration::from_secs(1),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        let entity = engine.node(engine.root()).unwrap().children[0];
        let node = engine.node(entity).unwrap();
        assert_eq!(node.style.role, Some(WidgetRole::ProgressBar));
        assert_eq!(node.semantic_label, Some("Working"));
        assert!(node.numeric.is_none());
        (
            engine.drawing(entity).unwrap().clone(),
            engine.changes().contains(Changes::ANIMATE),
        )
    };
    let (start, moving) = frame(0, false, false);
    assert!(moving);
    let (held, moving) = frame(300, true, false);
    assert!(!moving);
    assert_ne!(start, held);
    assert_eq!(frame(700, true, false), (held.clone(), false));
    assert_eq!(frame(710, false, false), (held, true));
    let (rest, moving) = frame(900, false, true);
    assert!(!moving);
    assert_eq!(frame(1200, false, true), (rest, false));
}

#[test]
fn retained_sampling_preserves_drawings_held_by_the_host() {
    let mut engine = Engine::default();
    engine.enable_retained_drawing_animation();
    engine
        .frame_declarations(|cx| {
            loading_indicator(cx, LoadingKind::Morph, "Working", LoadingOptions::default());
        })
        .unwrap();
    let entity = engine.node(engine.root()).unwrap().children[0];
    let initial = engine.drawing(entity).unwrap().clone();
    let original = (*initial).clone();
    let mut dirty = Vec::new();
    for ms in [100, 240, 310] {
        engine.set_time(FrameTime {
            now: Duration::from_millis(ms),
            ..Default::default()
        });
        dirty.clear();
        engine.sample_animated_drawings(&mut dirty);
        assert_eq!(dirty, [entity]);
        assert_eq!(*initial, original);
    }
    assert_ne!(engine.drawing(entity).unwrap().as_ref(), &original);
}

#[test]
fn cubic_easing_and_centered_aspect_match_the_upstream_specs() {
    assert!((draw::ease_in_out(0.25) - 0.1291).abs() < 1e-3);
    assert!(draw::overshoot(0.1) < 0. && draw::overshoot(0.9) > 1.);
    assert_eq!(LoadingKind::BouncingDots.aspect(), 1.15);
    assert_eq!(LoadingKind::LinearDots.aspect(), 0.9375);
    let pose =
        LoadingKind::Morph.drawing(100., 40., Duration::ZERO, true, LoadingOptions::default());
    let DrawingCommand::RoundedFill(path, _, _) = &pose.commands()[0] else {
        panic!()
    };
    assert!((path.bounding_box().center().x - 50.).abs() < 1e-8);
    assert!((path.bounding_box().center().y - 20.).abs() < 1e-8);
}
