#![cfg(not(target_arch = "wasm32"))]

use kurbo::{Affine, Rect, Stroke};
use peniko::{Color, Fill};
use plico_renderer::{Scene, image::RasterImage, style::CornerRadii};

const FACE: Rect = Rect::new(10., 10., 90., 90.);
const RED: Color = Color::from_rgba8(255, 0, 0, 255);
const BLUE: Color = Color::from_rgba8(56, 189, 248, 255);

fn draw_rect(scene: &mut Scene, rect: Rect, color: Color) {
    scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &rect);
}

fn render(scene: &Scene) -> image::RgbaImage {
    plico_shell::renderer::render_to_image(scene, 100, 100, Color::BLACK)
        .expect("offscreen scene render")
}

#[test]
fn rounded_native_widget_is_clipped_without_overflow_hidden() {
    let mut widget = Scene::new();
    let local = Rect::new(0., 0., 80., 80.);
    widget.push_box_clip(Affine::IDENTITY, local, CornerRadii::uniform(12.), 0.);
    draw_rect(&mut widget, local, RED);
    widget.pop_layer();

    let mut scene = Scene::new();
    scene.append_scene(widget, Affine::translate((10., 10.)));
    let image = render(&scene);
    assert_eq!(image.get_pixel(10, 10).0, [0, 0, 0, 255]);
    assert_eq!(image.get_pixel(20, 20).0, [255, 0, 0, 255]);
}

#[test]
fn node_background_preserves_individual_corner_radii() {
    let mut scene = Scene::new();
    scene.draw_box_fill(
        Affine::IDENTITY,
        FACE,
        CornerRadii {
            top_left: 0.,
            top_right: 20.,
            bottom_right: 0.,
            bottom_left: 20.,
        },
        1.,
        RED,
    );

    let image = render(&scene);
    assert_eq!(image.get_pixel(11, 11).0, [255, 0, 0, 255]);
    assert_eq!(image.get_pixel(88, 11).0, [0, 0, 0, 255]);
    assert_eq!(image.get_pixel(88, 88).0, [255, 0, 0, 255]);
    assert_eq!(image.get_pixel(11, 88).0, [0, 0, 0, 255]);
}

#[test]
fn side_specific_border_respects_the_outer_corner_radius() {
    let mut scene = Scene::new();
    scene.push_box_clip(Affine::IDENTITY, FACE, CornerRadii::uniform(16.), 0.);
    draw_rect(
        &mut scene,
        Rect::new(10., 10., 90., 14.),
        Color::from_rgba8(0, 160, 255, 255),
    );
    scene.pop_layer();

    let image = render(&scene);
    assert_eq!(
        image.get_pixel(10, 12).0,
        [0, 0, 0, 255],
        "the top border must not leave a square corner outside its radius"
    );
    assert_eq!(image.get_pixel(50, 12).0, [0, 160, 255, 255]);
}

#[test]
fn transparent_scene_background_preserves_zero_alpha() {
    let scene = Scene::new();
    let image = plico_shell::renderer::render_to_image(&scene, 16, 16, Color::TRANSPARENT)
        .expect("render transparent scene");
    assert_eq!(image.get_pixel(8, 8).0, [0, 0, 0, 0]);
}

#[test]
fn decoded_raster_image_reaches_offscreen_pixels() {
    use image::ImageEncoder as _;

    let mut encoded = Vec::new();
    image::codecs::png::PngEncoder::new(&mut encoded)
        .write_image(&[20, 180, 240, 255], 1, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    let raster = RasterImage::decode(&encoded).unwrap();
    let mut scene = Scene::new();
    scene.draw_image(
        raster.brush().into(),
        Affine::translate((20., 20.)) * Affine::scale(60.),
    );

    let image = render(&scene);
    assert_eq!(image.get_pixel(50, 50).0, [20, 180, 240, 255]);
    assert_eq!(image.get_pixel(10, 10).0, [0, 0, 0, 255]);
}

fn append_transformed_child(scene: &mut Scene, bounds: Rect) {
    let mut child = Scene::new();
    draw_rect(&mut child, bounds, RED);
    scene.append_scene(child, Affine::translate((120., 0.)));
}

#[test]
fn offscreen_parent_clip_still_applies_to_transformed_descendant() {
    let bounds = Rect::new(-100., 10., -50., 60.);
    let mut scene = Scene::new();
    scene.push_clip_layer(Affine::IDENTITY, &bounds);
    append_transformed_child(&mut scene, bounds);
    scene.pop_layer();

    let image = render(&scene);
    assert_eq!(image.get_pixel(30, 30).0[..3], [0, 0, 0]);
}

#[test]
fn offscreen_parent_opacity_still_applies_to_transformed_descendant() {
    let mut scene = Scene::new();
    scene.push_opacity_layer(0.5);
    append_transformed_child(&mut scene, Rect::new(-100., 10., -50., 60.));
    scene.pop_layer();

    let image = render(&scene);
    let pixel = image.get_pixel(30, 30).0;
    assert!(
        (120..=136).contains(&pixel[0]) && pixel[1] == 0 && pixel[2] == 0,
        "expected half-opacity red, got {pixel:?}"
    );
}

#[test]
fn outline_paints_outside_the_border_box_without_changing_geometry() {
    let face = Rect::new(20., 20., 60., 60.);
    let mut scene = Scene::new();
    scene.stroke(
        &Stroke::new(2.),
        Affine::IDENTITY,
        BLUE,
        None,
        &face.inflate(3., 3.),
    );
    draw_rect(&mut scene, face, Color::WHITE);

    let image = render(&scene);
    assert_eq!(image.get_pixel(17, 30).0, [56, 189, 248, 255]);
    assert_eq!(image.get_pixel(20, 30).0, [255, 255, 255, 255]);
}
