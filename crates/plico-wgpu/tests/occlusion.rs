use crate::image_fixture::solid_pixel;
use crate::prelude::*;
use plico_wgpu::image::ImageQuad;

fn image() -> ImageQuad {
    ImageQuad::new(
        Quad::new([40., 40., 64., 64.], [1.; 4]),
        solid_pixel([255, 0, 0, 255]),
    )
}

#[plico_test::gpu]
fn opaque_cover_culls_hidden_work_before_resource_preparation_with_identical_pixels(
    mut renderer: Renderer,
) {
    let hidden = Quad::new([24., 24., 120., 80.], [0.2, 0.7, 0.3, 0.5]);
    let hidden_image = image();
    let cover = Quad::new([0., 0., 192., 144.], [0.1, 0.2, 0.8, 1.]);
    let draws = [
        Draw::Quad(&hidden),
        Draw::Image(&hidden_image),
        Draw::Quad(&cover),
    ];
    let culled = renderer.render_draws(&draws, [192, 144], [0.; 4]);
    let stats = renderer.batch_stats();
    assert_eq!(stats.occlusion_culled_draws, 2);
    assert_eq!(stats.instances, 1);
    assert_eq!(renderer.image_uploads(), 0, "hidden image uploaded");

    renderer.override_paths(|o| o.no_occlusion_culling = true);
    let complete = renderer.render_draws(&draws, [192, 144], [0.; 4]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 0);
    assert_eq!(renderer.batch_stats().instances, 3);
    assert_eq!(renderer.image_uploads(), 1);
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

    let culled = renderer.render_draws(&draws, [192, 144], [0.; 4]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 1);
    assert_eq!(&culled[4 * (4 * 192 + 3)..][..4], &[255, 0, 0, 255]);

    renderer.override_paths(|o| o.no_occlusion_culling = true);
    let complete = renderer.render_draws(&draws, [192, 144], [0.; 4]);
    assert_eq!(culled, complete);
}

#[plico_test::gpu]
fn hidden_isolated_layer_allocates_no_offscreen_target(mut renderer: Renderer) {
    use kurbo::Rect;

    let mut scene = Scene::new();
    scene.push_clipped_layer(0.6, &Rect::new(20., 20., 140., 110.));
    scene.fill_rgb([240, 40, 80], [20., 20., 140., 110.]);
    scene.pop_layer();
    scene.fill_rgb([20, 30, 50], [0., 0., 192., 144.]);

    let culled = renderer.render_full(&scene, [192, 144]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 1);
    assert_eq!(renderer.layer_frame_bytes(), 0);

    let mut oracle = crate::render_fixture::fresh_renderer();
    oracle.override_paths(|o| o.no_occlusion_culling = true);
    let complete = oracle.render_full(&scene, [192, 144]);
    assert!(oracle.layer_frame_bytes() > 0);
    assert_eq!(culled, complete);
}

#[plico_test::gpu]
fn opaque_panel_culls_the_stack_inside_its_rounded_edges(mut renderer: Renderer) {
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
    for disabled in [true, false] {
        renderer.override_paths(|o| o.no_occlusion_culling = disabled);
        renderer.render_draws(&draws, size, [0.; 4]);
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
        renderer.override_paths(|o| o.no_occlusion_culling = true);
        let reference = renderer.render_draws(&draws, size, background);
        let uploads = renderer.image_uploads();
        renderer.override_paths(|o| o.no_occlusion_culling = false);
        let actual = renderer.render_draws(&draws, size, background);
        let stats = renderer.batch_stats();
        assert_eq!(stats.occlusion_clipped_draws, u64::from(index != 3));
        assert_eq!(stats.instances, 2);
        assert_eq!(renderer.image_uploads(), uploads);
        assert_pixels!(actual, reference, 0, "moving cover {x}");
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
    let got = renderer.render_draws(&draws, [640, 480], [0.; 4]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 1);
    assert_eq!(renderer.image_uploads(), 0);
    renderer.override_paths(|o| o.no_occlusion_culling = true);
    let expected = renderer.render_draws(&draws, [640, 480], [0.; 4]);
    assert!(got == expected);
}

#[plico_test::gpu]
fn partial_occlusion_stops_at_backdrop_reads_and_keeps_layer_plans_local(mut renderer: Renderer) {
    use crate::scene_fixture::shader_scene;
    use kurbo::Rect;
    use plico_renderer::ShaderEffectId;

    let mut scene = Scene::new();
    scene.fill_rgba([25, 30, 50, 203], [2., 3., 714., 508.]);
    // Mirror the area behind the later panel into an uncovered part of the frame.
    let mirror =
        crate::render_fixture::backdrop_shader("return plico_backdrop_at(vec2f(1. - uv.x, uv.y));");
    scene.append(shader_scene(
        ShaderEffectId::new(),
        mirror,
        [720., 512.],
        1.,
        0.,
        &[],
    ));
    scene.fill_rgba([220, 85, 152, 128], [0., 0., 720., 512.]);
    scene.push_clipped_layer(0.7, &Rect::new(24., 40., 510., 475.));
    scene.fill_rgb([100, 30, 80], [30., 48., 498., 460.]);
    scene.fill_rgb([6, 44, 30], [50., 85., 375., 430.]);
    scene.pop_layer();
    scene.fill_rgb([25, 100, 95], [360., 4., 715., 510.]);
    let actual = renderer.render_full(&scene, [720, 512]);
    assert_eq!(renderer.batch_stats().occlusion_clipped_draws, 1);
    renderer.override_paths(|o| o.no_occlusion_culling = true);
    let expected = renderer.render_full(&scene, [720, 512]);
    assert_pixels!(actual, expected, 0, "backdrop read");
}
