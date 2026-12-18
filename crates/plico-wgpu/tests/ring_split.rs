use kurbo::{Affine, Rect, RoundedRect, Stroke};
use peniko::{BlendMode, Color};
use plico_renderer::Scene;
use plico_wgpu::{Draw, Quad, Renderer};

fn ring(rect: [f32; 4], radius: f32) -> Quad {
    let mut quad = Quad::new(rect, [0.; 4]);
    quad.radii = [radius; 4];
    quad.border_width = 2.;
    quad.border_color = [0.2, 0.6, 1., 0.85];
    quad
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn continuous_inside_borders_match_unsplit_pixels() {
    let mut split = pollster::block_on(Renderer::new()).unwrap();
    let mut whole = pollster::block_on(Renderer::new()).unwrap();
    whole.force_no_ring_splitting(true);
    for (radius, smoothing, width) in [(21., 1., 1.75), (72., 0.5, 8.), (4., 1., 12.)] {
        let mut scene = Scene::new();
        scene.draw_inside_border(
            Affine::IDENTITY,
            Rect::new(31.25, 27.5, 932.75, 638.75),
            plico_renderer::style::CornerRadii::uniform(radius),
            smoothing,
            width,
            Color::from_rgba8(64, 160, 255, 220),
        );
        let render = |renderer: &mut Renderer| {
            renderer
                .render_scene(&scene, [1024, 720], [0.03, 0.04, 0.06, 1.], false)
                .unwrap()
        };
        let expected = render(&mut whole);
        let actual = render(&mut split);
        assert_eq!(split.batch_stats().ring_split_quads, 1);
        assert_eq!(whole.batch_stats().ring_split_quads, 0);
        assert_eq!(actual.iter().zip(&expected).position(|(a, b)| a != b), None);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn large_border_only_quads_skip_their_transparent_interior_exactly() {
    let cases = [
        ring([31.25, 27.5, 901.5, 611.25], 0.),
        ring([31.25, 27.5, 901.5, 611.25], 72.),
    ];
    let mut split = pollster::block_on(Renderer::new()).unwrap();
    let mut whole = pollster::block_on(Renderer::new()).unwrap();
    whole.force_no_ring_splitting(true);
    for quad in &cases {
        let expected = whole
            .render_items(&[Draw::Quad(quad)], [1024, 720], [0.03, 0.04, 0.06, 1.], 0.)
            .unwrap();
        let actual = split
            .render_items(&[Draw::Quad(quad)], [1024, 720], [0.03, 0.04, 0.06, 1.], 0.)
            .unwrap();
        assert_eq!(actual, expected);
        assert_eq!(whole.batch_stats().ring_split_quads, 0);
        assert_eq!(whole.batch_stats().instances, 1);
        assert_eq!(whole.batch_stats().draw_calls, 1);
        assert_eq!(split.batch_stats().ring_split_quads, 1);
        assert_eq!(split.batch_stats().instances, 4);
        assert_eq!(split.batch_stats().draw_calls, 4);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn small_and_nontransparent_fills_remain_single_draws() {
    let small = ring([0., 0., 64., 64.], 8.);
    let mut filled = ring([0., 0., 900., 600.], 32.);
    filled.colors = [[0.1, 0.2, 0.3, 0.01]; 2];
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for quad in [&small, &filled] {
        renderer
            .render_items(&[Draw::Quad(quad)], [1024, 720], [0.; 4], 0.)
            .unwrap();
        assert_eq!(renderer.batch_stats().ring_split_quads, 0);
        assert_eq!(renderer.batch_stats().instances, 1);
        assert_eq!(renderer.batch_stats().draw_calls, 1);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn split_rings_preserve_damage_and_cropped_layer_coordinates() {
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    oracle.force_no_ring_splitting(true);
    for frame in 0..6 {
        let mut scene = Scene::new();
        scene.push_layer(
            BlendMode::default(),
            0.8,
            Affine::IDENTITY,
            &Rect::new(80., 50., 940., 650.),
            None,
        );
        scene.stroke(
            &Stroke::new(2.),
            Affine::translate((frame as f64 * 0.375, 0.)),
            Color::from_rgba8(64, 160, 255, 220),
            None,
            &RoundedRect::from_rect(Rect::new(96., 64., 920., 632.), 48.),
        );
        scene.pop_layer();
        let actual = partial
            .render_scene(&scene, [1024, 720], [0.03, 0.04, 0.06, 1.], true)
            .unwrap();
        let expected = oracle
            .render_scene(&scene, [1024, 720], [0.03, 0.04, 0.06, 1.], false)
            .unwrap();
        assert_eq!(actual, expected, "frame {frame}");
        let stats = partial.batch_stats();
        if frame == 0 {
            assert_eq!(stats.layer_color_passes, 1);
        }
        assert_eq!(
            stats.ring_split_quads, stats.layer_color_passes,
            "frame {frame}"
        );
        assert_eq!(oracle.batch_stats().ring_split_quads, 0);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn raster_rings_skip_only_proven_transparent_pixels() {
    use kurbo::Shape;
    use plico_renderer::{corner_shape::corner_shape, style::CornerRadii};

    let outer = Rect::new(90., 70., 910., 630.);
    let radii = CornerRadii::uniform(30.);
    let border = 2.;
    let mut ring = corner_shape(outer, radii, 1.).into_bez_path();
    let inner = corner_shape(outer.inset(-border), radii.inset(border as f32), 1.);
    ring.extend(inner.into_bez_path().elements().iter().copied());

    let size = [1024, 720];
    let background = [0.03, 0.04, 0.06, 1.];
    let mut split = pollster::block_on(Renderer::new()).unwrap();
    let mut whole = pollster::block_on(Renderer::new()).unwrap();
    whole.force_no_ring_splitting(true);
    for frame in 0..6 {
        split.force_general_pipelines(frame % 2 == 1);
        whole.force_general_pipelines(frame % 2 == 1);
        let mut scene = Scene::new();
        scene.push_layer(
            BlendMode::default(),
            0.8,
            Affine::IDENTITY,
            &Rect::new(91., 71., 940., 650.),
            None,
        );
        let mut path = ring.clone();
        if frame == 3 {
            // An island of ink across the center rules out splitting.
            path.extend(Rect::new(400., 320., 600., 380.).path_elements(0.1));
        }
        scene.fill(
            peniko::Fill::EvenOdd,
            Affine::translate((frame as f64 * 0.375, 0.)),
            Color::from_rgba8(64, 160, 255, 220),
            None,
            &path,
        );
        scene.pop_layer();
        let actual = split.render_scene(&scene, size, background, true).unwrap();
        let expected = whole.render_scene(&scene, size, background, false).unwrap();
        assert!(actual == expected, "frame {frame}");
        assert_eq!(
            split.batch_stats().ring_split_quads,
            u64::from(frame != 3),
            "frame {frame}"
        );
        if frame == 0 {
            assert_eq!(split.batch_stats().instances, whole.batch_stats().instances);
            assert_eq!(
                split.batch_stats().draw_calls,
                whole.batch_stats().draw_calls
            );
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn adjacent_box_fill_and_border_preserve_source_over() {
    use plico_renderer::style::CornerRadii;

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let size = [240, 132];
    let background = [0.12, 0.25, 0.34, 0.7];
    for general in [true, false] {
        renderer.force_general_pipelines(general);
        for smoothing in [0., 0.5, 1.] {
            let mut scene = Scene::new();
            let bounds = Rect::new(8., 6., 232., 126.);
            let radii = CornerRadii::uniform(22.);
            scene.draw_box_fill(
                Affine::IDENTITY,
                bounds,
                radii,
                smoothing,
                Color::from_rgba8(215, 70, 30, 152),
            );
            scene.draw_inside_border(
                Affine::IDENTITY,
                bounds,
                radii,
                smoothing,
                2.,
                Color::from_rgba8(25, 95, 210, 187),
            );
            let prepared = renderer.prepare_scene(&scene, size).unwrap();
            let draws = prepared.draws();
            let [Draw::Quad(fill), Draw::Quad(rim)] = draws.as_slice() else {
                panic!("expected two analytical commands");
            };
            let actual = renderer.render_items(&draws, size, background, 0.).unwrap();
            assert_eq!(renderer.batch_stats().instances, 1);
            // Break adjacency without changing any pixels.
            let spacer = Quad::new([1., 1., 1., 1.], [0.; 4]);
            let separate = [Draw::Quad(fill), Draw::Quad(&spacer), Draw::Quad(rim)];
            let expected = renderer
                .render_items(&separate, size, background, 0.)
                .unwrap();
            assert!(renderer.batch_stats().instances >= 3);
            let error = actual
                .iter()
                .zip(expected)
                .map(|(a, b)| a.abs_diff(b))
                .max()
                .unwrap();
            assert!(
                error <= 2,
                "general={general} smoothing={smoothing} error={error}"
            );
            let mut clipped = **rim;
            clipped.clip = Some([0., 0., 100., 100.]);
            renderer
                .render_items(
                    &[Draw::Quad(fill), Draw::Quad(&clipped)],
                    size,
                    background,
                    0.,
                )
                .unwrap();
            assert!(renderer.batch_stats().instances >= 2);
        }
    }
}
