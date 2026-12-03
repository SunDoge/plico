use super::*;
use crate::drawing::{DrawingCommand, PathPaint};
use kurbo::{Affine, Rect, Shape};

fn geometry(
    kind: LoadingKind,
    cycles: f64,
    still: bool,
    options: LoadingOptions,
) -> Vec<(Rect, f32)> {
    let drawing = kind.drawing(
        100. * kind.aspect(),
        100.,
        std::time::Duration::from_secs_f64(cycles * kind.cycle().as_secs_f64()),
        still,
        options,
    );
    let mut transform = Affine::IDENTITY;
    let mut transforms = Vec::new();
    drawing
        .commands()
        .iter()
        .filter_map(|command| match command {
            DrawingCommand::Path(path, PathPaint::Fill { opacity, .. }) => {
                Some(((transform * path.clone()).bounding_box(), *opacity))
            }
            DrawingCommand::RoundedFill(rect, _, opacity) => {
                Some(((transform * rect.to_path(0.025)).bounding_box(), *opacity))
            }
            DrawingCommand::RoundedStroke {
                rect,
                opacity,
                width,
                ..
            } => Some((
                rect.bounding_box().inflate(width / 2., width / 2.),
                *opacity,
            )),
            DrawingCommand::PushTransform(local) => {
                transforms.push(transform);
                transform *= *local;
                None
            }
            DrawingCommand::PopTransform => {
                transform = transforms.pop().unwrap();
                None
            }
            _ => panic!("expected indicator geometry"),
        })
        .collect()
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-5,
        "got {actual}, expected {expected}"
    );
}

#[test]
fn alternating_bounce_and_static_dot_center_use_the_source_poses() {
    let kind = LoadingKind::BouncingDots;
    let options = LoadingOptions::default();
    for (phase, y) in [(0., 32.), (1., 57.), (2., 32.)] {
        let paths = geometry(kind, phase, false, options);
        close(paths[0].0.center().y, y);
        close(paths[0].0.center().x, 12.5);
        close(paths[2].0.center().x, 102.5);
    }
    for (dot, _) in geometry(kind, 0., true, options) {
        close(dot.center().y, 50.);
    }
}

#[test]
fn gathering_blocks_hold_inward_before_rotating() {
    let opt = LoadingOptions::default();
    let initial = geometry(LoadingKind::Gather, 0., false, opt);
    let pulled = geometry(LoadingKind::Gather, 0.3, false, opt);
    let rotated = geometry(LoadingKind::Gather, 0.6, false, opt);
    close(initial[0].0.x0, 0.);
    close(pulled[0].0.x0, 0.211 * 38.);
    close(pulled[0].0.y0, 0.211 * 38.);
    close(rotated[0].0.x1, 100. - 0.211 * 38.);
    close(rotated[0].0.y0, 0.211 * 38.);
}

#[test]
fn waves_change_origin_and_sweeps_change_phase_by_axis() {
    let opt = LoadingOptions::default();
    let centered = geometry(LoadingKind::Wave, 0., false, opt);
    let bottom = geometry(
        LoadingKind::Wave,
        0.,
        false,
        LoadingOptions {
            origin: WaveOrigin::Bottom,
            ..opt
        },
    );
    close(centered[0].0.y0, 35.);
    close(bottom[0].0.y0, 70.);
    for (bar, _) in bottom {
        close(bar.y1, 100.);
    }
    let rows = geometry(
        LoadingKind::Blocks,
        0.1,
        false,
        LoadingOptions {
            sweep: Sweep::Rows,
            ..opt
        },
    );
    let cols = geometry(
        LoadingKind::Blocks,
        0.1,
        false,
        LoadingOptions {
            sweep: Sweep::Columns,
            ..opt
        },
    );
    close(rows[0].0.width(), rows[1].0.width());
    close(cols[0].0.width(), cols[3].0.width());
    assert!((rows[0].0.width() - rows[3].0.width()).abs() > 1.);
}

#[test]
fn ripple_direction_reverses_the_same_eased_ring() {
    let opt = LoadingOptions::default();
    let inward = geometry(
        LoadingKind::Ripple,
        0.25,
        false,
        LoadingOptions {
            direction: RippleDirection::In,
            ..opt
        },
    );
    let outward = geometry(LoadingKind::Ripple, 0.75, false, opt);
    assert_eq!(inward[0], outward[0]);
    let still = geometry(LoadingKind::Ripple, 0.25, true, opt);
    for (i, (ring, alpha)) in still.iter().enumerate() {
        close(ring.width(), (i + 1) as f64 * 100. / 3.);
        assert_eq!(*alpha, 0.4);
    }
}

#[test]
fn still_mark_uses_all_eight_four_pixel_clusters() {
    let paths = geometry(LoadingKind::Loading, 0., true, LoadingOptions::default());
    assert_eq!(paths.len(), 32);
    close(paths[0].0.x0, 80.);
    close(paths[0].0.y0, 40.);
    assert!(paths.iter().all(|(_, alpha)| *alpha == 0.6));
}
