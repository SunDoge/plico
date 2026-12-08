use plico::VisibleRegion;

#[test]
fn clipping_handles_empty_touching_and_unknown_bounds_conservatively() {
    let viewport = VisibleRegion::from_rect([10., 20., 110., 220.]);
    assert!(viewport.intersects([0., 0., 11., 21.]));
    assert!(!viewport.intersects([0., 0., 10., 20.]));
    assert!(!viewport.intersects([30., 30., 30., 40.]));
    assert!(viewport.intersects([f32::NAN, 0., 1., 1.]));
    assert_eq!(viewport.intersect(VisibleRegion::UNBOUNDED), viewport);
    assert_eq!(
        viewport.intersect(VisibleRegion::EMPTY),
        VisibleRegion::EMPTY
    );
    assert_eq!(
        viewport
            .intersect(VisibleRegion::from_rect([20., 30., 50., 60.]))
            .bounds(),
        Some([20., 30., 50., 60.])
    );
    assert!(!VisibleRegion::EMPTY.intersects([f32::NAN; 4]));
    assert_eq!(
        VisibleRegion::from_rect([0., 0., f32::INFINITY, 1.]),
        VisibleRegion::UNBOUNDED
    );
    assert_eq!(VisibleRegion::from_size([0., 100.]), VisibleRegion::EMPTY);
    assert_eq!(
        viewport.overscan([5., 10.]).bounds(),
        Some([5., 10., 115., 230.])
    );
}

#[test]
fn transformed_viewports_support_pan_zoom_rotation_and_singular_fallback() {
    let viewport = VisibleRegion::from_size([100., 200.]);
    assert_eq!(
        viewport.to_local([2., 0., 0., 2., -20., -40.]).bounds(),
        Some([10., 20., 60., 120.])
    );
    assert_eq!(
        viewport.to_local([0., 1., -1., 0., 0., 0.]).bounds(),
        Some([0., -100., 200., 0.])
    );
    assert_eq!(viewport.to_local([0.; 6]), VisibleRegion::UNBOUNDED);
    assert_eq!(viewport.to_local([f32::NAN; 6]), VisibleRegion::UNBOUNDED);
    assert_eq!(VisibleRegion::EMPTY.to_local([0.; 6]), VisibleRegion::EMPTY);
    // Rotated AABBs may include extra content but must contain all inverse corners.
    for [a, b, c, d, tx, ty] in [
        [0.8_f32, 0.6, -0.6, 0.8, 12.5, -7.25],
        [1., 0.25, 0.5, 1., -3., 2.],
    ] {
        let local = viewport
            .to_local([a, b, c, d, tx, ty])
            .bounds()
            .unwrap()
            .map(f64::from);
        let [a, b, c, d, tx, ty] = [a, b, c, d, tx, ty].map(f64::from);
        for [x, y] in [[0., 0.], [100., 0.], [0., 200.], [100., 200.]] {
            let u = (d * (x - tx) - c * (y - ty)) / (a * d - b * c);
            let v = (a * (y - ty) - b * (x - tx)) / (a * d - b * c);
            assert!(local[0] <= u && local[2] >= u && local[1] <= v && local[3] >= v);
        }
    }
}

#[test]
fn fixed_rows_and_columns_are_bounded_without_scanning_the_collection() {
    let viewport = VisibleRegion::from_rect([200., 1000., 500., 1100.]);
    assert_eq!(viewport.rows(1_000_000, 20., 2), 48..57);
    assert_eq!(viewport.columns(1_000_000, 100., 1), 1..6);
    assert_eq!(
        VisibleRegion::from_rect([0., 20., 100., 40.]).rows(100, 20., 0),
        1..2
    );
    assert_eq!(
        VisibleRegion::from_rect([0., -100., 100., -1.]).rows(100, 20., 2),
        0..0
    );
    assert_eq!(viewport.rows(10, 20., 2), 0..0);
    assert_eq!(viewport.rows(0, 20., 2), 0..0);
    assert_eq!(viewport.rows(100, f32::NAN, 2), 0..100);
    assert_eq!(VisibleRegion::UNBOUNDED.rows(100, 20., 2), 0..100);
    assert_eq!(viewport.rows(100, 20., usize::MAX), 0..100);
}
