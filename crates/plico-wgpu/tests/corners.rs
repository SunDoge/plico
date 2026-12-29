//! Per-corner radii coverage: mygo-style individual corner rounding on quads
//! and shared scenes, which previously fell back to CPU raster with a
//! "nonuniform corner radii" rejection.
use crate::prelude::*;
use kurbo::RoundedRect;

#[track_caller]
fn check_alpha(pixels: &[u8], width: u32, cases: &[(u32, u32, u8, &str)]) {
    for &(x, y, alpha, description) in cases {
        assert_eq!(
            pixel_at(pixels, width, x, y)[3],
            alpha,
            "{description} at ({x},{y})"
        );
    }
}

#[plico_test::gpu]
fn quad_rounds_only_the_corners_with_a_radius(mut renderer: Renderer) {
    let size = [32, 32];
    // Top-left rounded, the other three corners stay square.
    let mut sheet = Quad::new([0., 0., 32., 32.], [1., 0., 0., 1.]);
    sheet.radii = [10., 0., 0., 0.];
    let image = renderer.render(&[sheet], size, [0.; 4], 0.).unwrap();
    check_alpha(
        &image,
        size[0],
        &[
            (0, 0, 0, "top-left corner is cut"),
            (31, 0, 255, "top-right stays square"),
            (31, 31, 255, "bottom-right stays square"),
            (0, 31, 255, "bottom-left stays square"),
            (3, 1, 0, "inside the top-left arc"),
            (16, 16, 255, "center covered"),
        ],
    );
    // Borders follow each corner independently: the ring keeps the arc of the
    // rounded corners (top-left, bottom-right) and sharp corners elsewhere.
    let mut bordered = Quad::new([2., 2., 28., 28.], [0., 0., 0., 0.]);
    bordered.radii = [8., 0., 8., 0.];
    bordered.border_width = 2.;
    bordered.border_color = [0., 0., 1., 1.];
    let image = renderer.render(&[bordered], size, [0.; 4], 0.).unwrap();
    check_alpha(
        &image,
        size[0],
        &[
            (2, 2, 0, "outside the rounded top-left arc"),
            (29, 2, 255, "square top-right corner covered"),
            (29, 29, 0, "outside the rounded bottom-right arc"),
            (2, 29, 255, "square bottom-left corner covered"),
            (16, 2, 255, "straight top band"),
            (16, 16, 0, "transparent interior"),
        ],
    );
}

#[plico_test::gpu]
fn shared_scenes_accept_nonuniform_corner_radii_without_a_cpu_fallback(mut renderer: Renderer) {
    let size = [64, 64];
    // A sheet rounded only on top, the pattern real layouts use for popovers.
    let sheet = RoundedRect::new(
        8.,
        8.,
        56.,
        48.,
        kurbo::RoundedRectRadii::new(12., 12., 0., 0.),
    );
    let mut scene = Scene::new();
    scene.fill_shape(Color::from_rgba8(40, 90, 220, 255), &sheet);
    let pixels = renderer
        .render_scene(&scene, size, [0.; 4], false)
        .expect("nonuniform corner radii must not be rejected");
    check_alpha(
        &pixels,
        size[0],
        &[
            (8, 8, 0, "top-left corner is rounded"),
            (8, 47, 255, "bottom-left stays square"),
            (32, 24, 255, "interior covered"),
        ],
    );
    // A mitered stroke keeps the arcs of the rounded corners (top-left,
    // bottom-left) and leaves the other corners sharp. The outer rect grows
    // by half the stroke width on every side.
    let mut scene = Scene::new();
    scene.stroke_shape(
        &kurbo::Stroke::new(2.).with_join(kurbo::Join::Miter),
        Color::from_rgba8(0, 128, 0, 255),
        &RoundedRect::new(
            12.,
            12.,
            52.,
            52.,
            kurbo::RoundedRectRadii::new(10., 0., 0., 10.),
        ),
    );
    let pixels = renderer
        .render_scene(&scene, size, [0.; 4], false)
        .expect("nonuniform stroked corners must not be rejected");
    check_alpha(
        &pixels,
        size[0],
        &[
            (10, 10, 0, "outside the rounded top-left arc"),
            (12, 52, 0, "outside the rounded bottom-left arc"),
            (52, 12, 255, "square top-right of the ring"),
            (52, 52, 255, "square bottom-right of the ring"),
            (32, 11, 255, "straight top band"),
            (32, 16, 0, "transparent inside the ring"),
        ],
    );
}

#[plico_test::gpu]
fn overlapping_adjacent_corners_shrink_proportionally_instead_of_inverting(mut renderer: Renderer) {
    let size = [32, 32];
    // Two corners of 12 on a 16-pixel edge must shrink to 8 each (16/2).
    // The whole top edge is then arc: the junction stays nearly covered
    // (no hole or inversion) and the bottom edge stays straight and square.
    let mut pinch = Quad::new([0., 0., 16., 32.], [1., 0., 0., 1.]);
    pinch.radii = [12., 12., 0., 0.];
    let image = renderer.render(&[pinch], size, [0.; 4], 0.).unwrap();
    assert_eq!(
        pixel_at(&image, size[0], 0, 0)[3],
        0,
        "corner still rounded"
    );
    assert!(
        pixel_at(&image, size[0], 8, 0)[3] > 200,
        "the arc junction stays covered: {}",
        pixel_at(&image, size[0], 8, 0)[3]
    );
    assert!(
        pixel_at(&image, size[0], 4, 0)[3] < pixel_at(&image, size[0], 8, 0)[3],
        "away from the junction the arc sags: {}/{}",
        pixel_at(&image, size[0], 4, 0)[3],
        pixel_at(&image, size[0], 8, 0)[3]
    );
    check_alpha(
        &image,
        size[0],
        &[
            (8, 31, 255, "bottom edge straight"),
            (0, 31, 255, "bottom-left stays square"),
        ],
    );
}

#[plico_test::gpu]
fn continuous_fill_and_content_clip_use_identical_coverage(mut renderer: Renderer) {
    let size = [160, 120];
    let rect = Rect::new(8.25, 8.25, 144.25, 108.25);
    let shape = plico_renderer::corner_shape::corner_shape(
        rect,
        plico_renderer::style::CornerRadii::uniform(18.),
        1.,
    );
    let mut filled = Scene::new();
    filled.fill_shape(Color::WHITE, &shape);
    let expected = renderer.render_full(&filled, size);
    let mut clipped = Scene::new();
    clipped.push_clip(&shape);
    clipped.fill_rect(Color::WHITE, [0., 0., 160., 120.]);
    clipped.pop_layer();
    let actual = renderer.render_full(&clipped, size);
    let maximum = expected
        .iter()
        .zip(&actual)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(
        maximum <= 2,
        "continuous fill/clip coverage differs by {maximum}"
    );
    assert_eq!(pixel_at(&actual, size[0], 8, 8)[3], 0);
    assert_eq!(pixel_at(&actual, size[0], 80, 60)[3], 255);
}
