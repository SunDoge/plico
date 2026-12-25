use crate::image_fixture::solid_pixel;
use crate::render_fixture::{render_draws, render_full};
use plico_renderer::Scene;
use plico_wgpu::{Draw, Quad, Renderer, image::ImageQuad};

fn image() -> ImageQuad {
    ImageQuad::new(
        Quad::new([40., 40., 64., 64.], [1.; 4]),
        solid_pixel([255, 0, 0, 255]),
    )
}

#[plico_test::gpu]
fn opaque_cover_culls_hidden_work_before_resource_preparation_with_identical_pixels() {
    let hidden = Quad::new([24., 24., 120., 80.], [0.2, 0.7, 0.3, 0.5]);
    let hidden_image = image();
    let cover = Quad::new([0., 0., 192., 144.], [0.1, 0.2, 0.8, 1.]);
    let draws = [
        Draw::Quad(&hidden),
        Draw::Image(&hidden_image),
        Draw::Quad(&cover),
    ];
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();

    let culled = render_draws(&mut renderer, &draws, [192, 144], [0.; 4]);
    let stats = renderer.batch_stats();
    assert_eq!(stats.occlusion_culled_draws, 2);
    assert_eq!(stats.instances, 1);
    assert_eq!(renderer.image_cache_stats().2, 0, "hidden image uploaded");

    renderer.force_no_occlusion_culling(true);
    let complete = render_draws(&mut renderer, &draws, [192, 144], [0.; 4]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 0);
    assert_eq!(renderer.batch_stats().instances, 3);
    assert_eq!(renderer.image_cache_stats().2, 1);
    assert_eq!(culled, complete);

    let mut invalid = image();
    invalid.alpha = f32::NAN;
    assert!(
        renderer
            .render_items(
                &[Draw::Image(&invalid), Draw::Quad(&cover)],
                [192, 144],
                [0.; 4],
                0.,
            )
            .is_err(),
        "occlusion must not hide invalid public input"
    );
}

#[plico_test::gpu]
fn rounded_cover_culls_its_interior_and_keeps_visible_corners(mut renderer: Renderer) {
    let hidden = Quad::new([39.25, 38.75, 75.5, 45.25], [0.2, 0.7, 0.3, 0.5]);
    let corner = Quad::new([2.25, 3.75, 12.5, 13.25], [1., 0., 0., 1.]);
    let mut cover = Quad::new([2.25, 3.75, 160., 120.], [0.1, 0.2, 0.8, 1.]);
    cover.radii = [29.5, 11.25, 24.75, 6.5];
    cover.clip = Some([1.75, 3.25, 155.5, 110.5]);
    cover.clip_antialias = true;
    let draws = [Draw::Quad(&hidden), Draw::Quad(&corner), Draw::Quad(&cover)];

    let culled = render_draws(&mut renderer, &draws, [192, 144], [0.; 4]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 1);
    assert_eq!(&culled[4 * (4 * 192 + 3)..][..4], &[255, 0, 0, 255]);

    renderer.force_no_occlusion_culling(true);
    let complete = render_draws(&mut renderer, &draws, [192, 144], [0.; 4]);
    assert_eq!(culled, complete);
}

#[plico_test::gpu]
fn hidden_isolated_layer_allocates_no_offscreen_target() {
    use kurbo::Rect;
    use peniko::Color;

    let mut scene = Scene::new();
    scene.push_clipped_layer(0.6, &Rect::new(20., 20., 140., 110.));
    scene.fill_shape(
        Color::from_rgb8(240, 40, 80),
        &Rect::new(20., 20., 140., 110.),
    );
    scene.pop_layer();
    scene.fill_shape(Color::from_rgb8(20, 30, 50), &Rect::new(0., 0., 192., 144.));

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let culled = render_full(&mut renderer, &scene, [192, 144]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 1);
    assert_eq!(renderer.layer_frame_bytes(), 0);

    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    oracle.force_no_occlusion_culling(true);
    let complete = render_full(&mut oracle, &scene, [192, 144]);
    assert!(oracle.layer_frame_bytes() > 0);
    assert_eq!(culled, complete);
}

#[plico_test::gpu]
fn opaque_panel_culls_the_stack_inside_its_rounded_edges() {
    let size = [1920, 1080];
    let mut quads = (0..12)
        .map(|index| Quad::new([8., 8., 1904., 1064.], [index as f32 / 24., 0.2, 0.5, 0.75]))
        .collect::<Vec<_>>();
    let mut cover = Quad::new(
        [0., 0., size[0] as f32, size[1] as f32],
        [0.08, 0.12, 0.2, 1.],
    );
    cover.radii = [6.; 4];
    quads.push(cover);
    let draws = quads.iter().map(Draw::Quad).collect::<Vec<_>>();
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for disabled in [true, false] {
        renderer.force_no_occlusion_culling(disabled);
        render_draws(&mut renderer, &draws, size, [0.; 4]);
        let stats = renderer.batch_stats();
        if disabled {
            assert_eq!(stats.occlusion_culled_draws, 0);
            assert_eq!(stats.instances, 13);
        } else {
            assert_eq!(stats.occlusion_culled_draws, 12);
            assert_eq!(stats.instances, 1);
        }
    }
}

#[plico_test::gpu]
fn clipped_image_keeps_uv_alpha_and_source_when_opaque_covers_move(mut renderer: Renderer) {
    use crate::image_fixture::sample_image;
    use crate::render_fixture::assert_pixels_within;

    let mut photo = ImageQuad::new(
        Quad::new([-13.25, -5.5, 870., 623.], [1.; 4]),
        sample_image().0,
    );
    photo.alpha = 0.75;
    photo.uv = [0.1, 0.17, 0.7, 0.73];
    let size = [800, 600];
    let background = [0.2, 0.4, 0.1, 1.];
    for (index, x) in [44.75, 200., 520.25, 804., 30.].into_iter().enumerate() {
        let mut cover = Quad::new([x, 37.75, 540., 520.], [0.1, 0.2, 0.6, 1.]);
        cover.radii = [15.; 4];
        cover.shadow_smoothing = 1.;
        let draws = [Draw::Image(&photo), Draw::Quad(&cover)];
        renderer.force_no_occlusion_culling(true);
        let reference = render_draws(&mut renderer, &draws, size, background);
        let uploads = renderer.image_cache_stats().2;
        renderer.force_no_occlusion_culling(false);
        let actual = render_draws(&mut renderer, &draws, size, background);
        let stats = renderer.batch_stats();
        assert_eq!(stats.occlusion_clipped_draws, u64::from(index != 3));
        assert_eq!(stats.instances, 2);
        assert_eq!(renderer.image_cache_stats().2, uploads);
        assert_pixels_within(&actual, &reference, 0, format_args!("moving cover {x}"));
    }
}

#[plico_test::gpu]
fn combined_opaque_cores_can_remove_a_whole_image_before_upload(mut renderer: Renderer) {
    let photo = ImageQuad::new(
        Quad::new([20., 20., 550., 420.], [1.; 4]),
        solid_pixel([175, 12, 1, 185]),
    );
    let left = Quad::new([0., 0., 345., 480.], [0.9, 0.2, 0.1, 1.]);
    let right = Quad::new([280., 0., 330., 480.], [0.1, 0.8, 0.2, 1.]);
    let draws = [Draw::Image(&photo), Draw::Quad(&left), Draw::Quad(&right)];
    let got = render_draws(&mut renderer, &draws, [640, 480], [0.; 4]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 1);
    assert_eq!(renderer.image_cache_stats().2, 0);
    renderer.force_no_occlusion_culling(true);
    let expected = render_draws(&mut renderer, &draws, [640, 480], [0.; 4]);
    assert!(got == expected);
}

#[plico_test::gpu]
fn partial_occlusion_stops_at_backdrop_reads_and_keeps_layer_plans_local(mut renderer: Renderer) {
    use crate::render_fixture::assert_pixels_within;
    use crate::scene_fixture::{fill_rgb, fill_rgba, shader_scene};
    use kurbo::{Affine, Rect};
    use plico_renderer::{ShaderEffectId, ShaderEffectSource, TextContext};

    let mut scene = Scene::new();
    fill_rgba(&mut scene, [25, 30, 50, 203], [2., 3., 714., 508.]);
    // Mirror the area behind the later panel into an uncovered part of the frame.
    let mirror = ShaderEffectSource::with_backdrop(
        "fn plico_effect(uv: vec2f) -> vec4f { return plico_backdrop_at(vec2f(1. - uv.x, uv.y)); }",
        true,
    )
    .unwrap();
    scene.append_scene(
        shader_scene(
            &mut TextContext::new(),
            ShaderEffectId::new(),
            mirror,
            [720., 512.],
            1.,
            0.,
            &[],
        ),
        Affine::IDENTITY,
    );
    fill_rgba(&mut scene, [220, 85, 152, 128], [0., 0., 720., 512.]);
    scene.push_clipped_layer(0.7, &Rect::new(24., 40., 510., 475.));
    fill_rgb(&mut scene, [100, 30, 80], [30., 48., 498., 460.]);
    fill_rgb(&mut scene, [6, 44, 30], [50., 85., 375., 430.]);
    scene.pop_layer();
    fill_rgb(&mut scene, [25, 100, 95], [360., 4., 715., 510.]);
    let actual = render_full(&mut renderer, &scene, [720, 512]);
    assert_eq!(renderer.batch_stats().occlusion_clipped_draws, 1);
    renderer.force_no_occlusion_culling(true);
    let expected = render_full(&mut renderer, &scene, [720, 512]);
    assert_pixels_within(&actual, &expected, 0, format_args!("backdrop read"));
}
