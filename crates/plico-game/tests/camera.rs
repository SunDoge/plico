use plico::drawing::{Point, Rect, RoundedRect};
use plico_game::{Camera, integer_fit};
use plico_render::{Composition, still};
use plico_tree::prelude::*;

#[test]
fn fit_uses_whole_device_pixels_even_when_the_canvas_overflows() {
    let viewport = Rect::new(10., 20., 1010., 620.);
    assert_eq!(
        integer_fit([480, 270], viewport, 2.),
        (Rect::new(30., 50., 990., 590.), 4)
    );
    let (small, k) = integer_fit([480, 270], Rect::new(0., 0., 100., 100.), 2.);
    assert_eq!((k, small.width(), small.height()), (1, 240., 135.));
    assert_eq!(integer_fit([0, 270], viewport, 2.), (Rect::ZERO, 0));
}

#[test]
fn view_relative_input_and_visible_bounds_follow_the_rotated_camera() {
    let camera = Camera {
        position: Point::new(17., 4.),
        zoom: 2.,
        rotation: 90.,
    };
    let viewport = Rect::new(35., 10., 435., 310.);
    let world = camera.to_world(viewport, Point::new(300., 150.));
    assert!(world.distance(Point::new(17., 54.)) < 1e-9);
    assert!((camera.transform(viewport) * world).distance(Point::new(335., 160.)) < 1e-9);
    let bounds = camera.visible(viewport);
    assert!((bounds.width() - 150.).abs() < 1e-9 && (bounds.height() - 200.).abs() < 1e-9);
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn snaps_tiles_to_pixels_and_clips_rotated_drawings() {
    let viewport = Rect::new(4., 4., 100., 100.);
    let world = Rect::new(0., 0., 16., 16.);
    let draw = |camera: Camera, rect: Rect| {
        let Camera {
            position,
            zoom,
            rotation,
        } = camera;
        let mut comp = Composition::new(208, 208, 1, move |ui: &mut Ui<'_>, _| {
            canvas(
                (position, zoom, rotation, viewport, rect),
                |&(position, zoom, rotation, viewport, rect), frame, d| {
                    Camera {
                        position,
                        zoom,
                        rotation,
                    }
                    .draw(d, viewport, frame.device_scale, |d| {
                        d.fill_rounded_rect(
                            RoundedRect::from_rect(rect, 0.),
                            Color::Literal(0xff0000),
                        );
                    });
                    false
                },
            )
            .size(104., 104.)
            .background(Color::Literal(0x000000))
            .show(ui);
        })
        .scale(2.);
        still(&mut comp, 0).unwrap()
    };
    let snapped = draw(
        Camera {
            position: Point::new(10.3, 7.77),
            zoom: 3.,
            rotation: 0.,
        },
        world,
    );
    let mut red = 0;
    for &p in snapped.rgba().as_chunks::<4>().0 {
        assert!(
            p == [255, 0, 0, 255] || p == [0, 0, 0, 255],
            "partly covered pixel {p:?}"
        );
        red += usize::from(p[0] == 255);
    }
    assert_eq!(red, 96 * 96);
    let rotated = draw(
        Camera {
            rotation: 45.,
            ..Default::default()
        },
        Rect::new(-200., -200., 200., 200.),
    );
    let color = |x: usize, y: usize| &rotated.rgba()[(y * 208 + x) * 4..(y * 208 + x) * 4 + 4];
    assert_eq!(color(100, 100), [255, 0, 0, 255]);
    assert_eq!(color(3, 100), [0, 0, 0, 255]);
    assert_eq!(color(203, 100), [0, 0, 0, 255]);
}
