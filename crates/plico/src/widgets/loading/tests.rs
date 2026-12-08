use super::*;
use crate::drawing::{DrawingCommand, PathPaint};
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
