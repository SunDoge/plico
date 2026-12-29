use super::*;
use crate::{Draw, Renderer, render_fixture::RenderFixture};

#[test]
fn small_tiles_skip_planning_but_can_still_be_hidden_by_a_panel() {
    let tile = Quad::new([8., 8., 24., 24.], [1.; 4]);
    let panel = Quad::new([0., 0., 96., 96.], [1.; 4]);
    let mut draws = vec![Draw::Quad(&tile); 128];
    let mut plan = Plan::default();
    assert_eq!(plan.build(DrawSource::Borrowed(&draws), 0, None), 0);
    assert_eq!(plan.draws.capacity(), 0);
    draws.push(Draw::Quad(&panel));
    assert_eq!(plan.build(DrawSource::Borrowed(&draws), 0, None), 128);
}

#[test]
fn later_opaque_rectangles_cull_only_fully_hidden_draws() {
    let hidden = Quad::new([20., 20., 10., 10.], [1., 0., 0., 0.5]);
    let crossing = Quad::new([95., 20., 10., 10.], [0., 1., 0., 0.5]);
    let cover = Quad::new([0., 0., 100., 100.], [0., 0., 1., 1.]);
    let draws = [
        Draw::Quad(&hidden),
        Draw::Quad(&crossing),
        Draw::Quad(&cover),
        Draw::Quad(&hidden),
    ];
    let mut plan = Plan::default();
    assert_eq!(plan.build(DrawSource::Borrowed(&draws), 0, None), 1);
    assert_eq!(plan.visibility(0), Visibility::Culled);
    assert_ne!(plan.visibility(1), Visibility::Culled);
    assert_ne!(plan.visibility(2), Visibility::Culled);
    assert_eq!(
        plan.draws.len(),
        3,
        "draws after the last cover need no plan"
    );
    assert_eq!(plan.build(DrawSource::Borrowed(&draws[2..]), 0, None), 0);
    assert!(
        plan.draws.is_empty(),
        "a background alone cannot occlude anything"
    );
}

#[plico_test::gpu]
fn continuous_panel_culls_its_center_without_hiding_content_near_a_corner(mut renderer: Renderer) {
    let hidden = Quad::new([36., 36., 20., 20.], [1., 0., 0., 1.]);
    let corner = Quad::new([2., 2., 14., 14.], [0., 1., 0., 1.]);
    let mut cover = Quad::new([4.25, 4.25, 96., 96.], [0., 0., 1., 1.]);
    cover.radii = [18.; 4];
    cover.shadow_smoothing = 1.;
    let draws = [hidden, corner, cover];
    for general in [false, true] {
        renderer.override_paths(|o| o.general_pipelines = general);
        renderer.override_paths(|o| o.no_occlusion_culling = true);
        let intended = renderer.render(&draws, [104, 104], [0.; 4], 0.).unwrap();
        renderer.override_paths(|o| o.no_occlusion_culling = false);
        let culled = renderer.render(&draws, [104, 104], [0.; 4], 0.).unwrap();
        assert!(culled == intended, "general pipelines: {general}");
        assert_eq!(renderer.batch_stats().occlusion_culled_draws, 1);
    }
}

#[test]
fn backdrop_barriers_stop_later_covers_from_reaching_prior_draws() {
    let mut plan = Plan {
        draws: vec![
            DrawInfo {
                visible: Some([10., 10., 20., 20.]),
                ..Default::default()
            },
            DrawInfo {
                barrier: true,
                ..Default::default()
            },
            DrawInfo {
                visible: Some([0., 0., 100., 100.]),
                opaque: Some([1., 1., 99., 99.]),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    assert_eq!(plan.mark_occluded(0, None, None), 0);
    assert_ne!(plan.visibility(0), Visibility::Culled);
}

#[test]
fn translucent_or_masked_fills_have_no_opaque_core() {
    let mut rounded = Quad::new([0., 0., 100., 100.], [0.; 4]);
    rounded.radii = [8.; 4];
    assert!(opaque_core(&rounded, false).is_none());
    let translucent = Quad::new([0., 0., 100., 100.], [0., 0., 0., 0.9]);
    assert!(opaque_core(&translucent, false).is_none());
    let opaque = Quad::new([0., 0., 100., 100.], [0., 0., 0., 1.]);
    assert!(opaque_core(&opaque, true).is_none());
}

#[test]
fn overlapping_cores_subtract_only_whole_pixels_once() {
    let target = [12, 16, 480, 320];
    let covers = [
        [-20., 40.25, 260.75, 250.75],
        [186.5, 108.5, 442.5, 379.],
        [210., 138., 240., 219.],
    ]
    .map(Cover::new);
    let mut areas = Vec::new();
    let mut saved = 0;
    std::assert_matches!(
        split(
            &mut areas,
            &mut saved,
            [1., 2., 600., 500.],
            target,
            &covers
        ),
        Visibility::Clipped(_)
    );
    let mut expected_saved = 0;
    for y in 16..336 {
        for x in 12..492 {
            let pixel = [x, y, 1, 1];
            let hidden = covers.iter().any(|core| {
                contains(
                    core.bounds,
                    [x as f32, y as f32, (x + 1) as f32, (y + 1) as f32],
                )
            });
            expected_saved += u64::from(hidden);
            let hits = areas
                .iter()
                .filter(|&&a| intersect_scissor(a, pixel).is_some())
                .count();
            assert_eq!(hits, usize::from(!hidden), "pixel {x},{y}");
        }
    }
    assert_eq!(saved, expected_saved);
    assert_eq!(
        areas.iter().copied().map(pixels).sum::<u64>() + saved,
        pixels(target)
    );
}

#[test]
fn tiny_or_fragmented_savings_keep_the_original_draw_and_consume_no_budget() {
    let target = [0, 0, 800, 800];
    let visible = [0., 0., 800., 800.];
    let mut areas = Vec::new();
    let mut saved = 0;
    let mut attempt =
        |target, covers: &[Cover]| split(&mut areas, &mut saved, visible, target, covers);
    assert_eq!(
        attempt(target, &[Cover::new([10., 10., 40., 400.])]),
        Visibility::Visible
    );
    // Enough overall coverage, too little saved per hardware replay.
    let small = [0, 0, 256, 256];
    assert_eq!(
        attempt(small, &[Cover::new([60., 60., 196., 196.])]),
        Visibility::Visible,
    );
    let holes: [_; 8] = std::array::from_fn(|i| {
        let y = i as f32 * 100.;
        Cover::new([30., y + 5., 760., y + 90.])
    });
    assert_eq!(attempt(target, &holes), Visibility::Visible);
    assert!(areas.is_empty());
    assert_eq!(saved, 0);
}

#[test]
fn split_attempt_limit_does_not_stop_whole_draw_culling() {
    let base = Quad::new([0., 0., 640., 480.], [0.7; 4]);
    let small = Quad::new([100., 100., 16., 16.], [0.2; 4]);
    let panel = Quad::new([32., 32., 576., 416.], [1.; 4]);
    let distant = Quad::new([700., 0., 300., 400.], [0.3; 4]);
    let mut draws = vec![Draw::Quad(&small), Draw::Quad(&base)];
    draws.extend(std::iter::repeat_n(
        Draw::Quad(&distant),
        MAX_SPLIT_ATTEMPTS,
    ));
    draws.push(Draw::Quad(&panel));
    let mut plan = Plan::default();
    assert_eq!(
        plan.build(DrawSource::Borrowed(&draws), 0, Some([0, 0, 1024, 480])),
        1
    );
    assert_eq!(plan.visibility(0), Visibility::Culled);
    assert!(plan.areas.is_empty());
}

#[test]
fn replay_budget_is_bounded_and_does_not_leak_into_following_frames() {
    let target = [0, 0, 640, 480];
    let background = Quad::new([0., 0., 640., 480.], [0., 0., 1., 0.2]);
    let panel = Quad::new([32., 32., 576., 416.], [1.; 4]);
    let mut draws = vec![Draw::Quad(&background); 100];
    draws.push(Draw::Quad(&panel));
    let mut plan = Plan::default();
    plan.build(DrawSource::Borrowed(&draws), 0, Some(target));
    assert_eq!(plan.areas.len(), MAX_PASS_PIECES);
    assert_eq!(plan.saved_pixels, 574 * 414 * (MAX_PASS_PIECES as u64 / 4));
    assert!(matches!(plan.visibility(99), Visibility::Clipped(_)));
    assert!(!matches!(plan.visibility(0), Visibility::Clipped(_)));
    plan.build(DrawSource::Borrowed(&draws[..1]), 0, Some(target));
    assert!(plan.areas.is_empty());
    assert_eq!(plan.visibility(99), Visibility::Visible);
    assert_eq!(plan.saved_pixels, 0);
}

#[plico_test::gpu]
fn partial_occlusion_preserves_fractional_gradients_transparency_and_merged_borders(
    mut renderer: Renderer,
) {
    let mut gradient = Quad::new([-12.25, 2.5, 679., 510.], [0.9, 0.1, 0.7, 0.73]);
    gradient.colors[1] = [0.2, 0.3, 0.9, 0.21];
    gradient.gradient = [0.02, 0.03, 0.85, 0.93];
    gradient.clip = Some([1.5, 6.75, 633.5, 471.]);
    gradient.clip_antialias = true;
    let mut fill = Quad::new([12., 14., 616., 452.], [0.1, 0.3, 0.7, 0.37]);
    fill.radii = [20.; 4];
    let mut border = fill;
    border.colors = [[0.; 4]; 2];
    border.border_color = [1., 1., 0., 0.8];
    border.border_width = 2.;
    let mut left = Quad::new([26.25, 14.25, 358.25, 443.], [0.8, 0.2, 0.25, 1.]);
    left.clip = Some([52.5, 9.25, 411., 439.25]);
    left.clip_antialias = true;
    left.radii = [17.5; 4];
    left.shadow_smoothing = 1.;
    let right = Quad::new([327.25, 78.5, 262.75, 381.], [0.1, 0.6, 0.3, 1.]);
    let draws = [&gradient, &fill, &border, &left, &right].map(Draw::Quad);
    for general in [false, true] {
        renderer.override_paths(|o| o.general_pipelines = general);
        renderer.override_paths(|o| o.no_occlusion_culling = true);
        let expected = renderer.render_draws(&draws, [640, 480], [0.1; 4]);
        let reference = renderer.batch_stats();
        renderer.override_paths(|o| o.no_occlusion_culling = false);
        let actual = renderer.render_draws(&draws, [640, 480], [0.1; 4]);
        let stats = renderer.batch_stats();
        assert_eq!(stats.instances, 4);
        assert_eq!(stats.instances, reference.instances);
        assert_eq!(stats.passes, reference.passes);
        assert_eq!(stats.occlusion_clipped_draws, 2);
        assert!(stats.occlusion_clipped_pixels > 300_000);
        assert_eq!(actual.iter().zip(&expected).position(|(a, b)| a != b), None);
    }
}

#[plico_test::gpu]
fn partial_occlusion_respects_damage_and_never_draws_in_gaps(mut renderer: Renderer) {
    let size = [768, 512];
    let base = Quad::new([1., 1., 766., 510.], [0.7, 0.2, 0.1, 0.6]);
    let cover = Quad::new([180.5, 30.25, 394., 452.], [0.1, 0.2, 0.3, 1.]);
    let draws = [Draw::Quad(&base), Draw::Quad(&cover)];
    renderer.override_paths(|o| o.no_occlusion_culling = true);
    let full = renderer.render_draws(&draws, size, [0.; 4]);
    renderer.override_paths(|o| o.no_occlusion_culling = false);
    for (regions, clipped) in [
        (&[[32, 41, 624, 389]][..], 1),
        (&[[32, 41, 300, 389], [380, 41, 276, 389]][..], 1),
        (&[[96, 64, 192, 64]][..], 0),
    ] {
        let mut expected = renderer.render_draws(&[], size, [0., 0., 1., 1.]);
        for &[x, y, w, h] in regions {
            for row in y..y + h {
                let start = ((row * size[0] + x) * 4) as usize;
                let range = start..start + w as usize * 4;
                expected[range.clone()].copy_from_slice(&full[range]);
            }
        }
        let encoder = renderer
            .encode_frame_regions(
                DrawSource::Borrowed(&draws),
                size,
                [0.; 4],
                0.,
                Some(regions),
            )
            .unwrap();
        let actual = renderer.read_frame(encoder, size).unwrap();
        assert_eq!(renderer.batch_stats().occlusion_clipped_draws, clipped);
        assert_eq!(
            actual.iter().zip(&expected).position(|(a, b)| a != b),
            None,
            "{regions:?}"
        );
    }
}

#[test]
fn later_small_covers_do_not_discard_large_savings() {
    let mut covers = [Cover::default(); 8];
    for (i, cover) in covers.iter_mut().enumerate() {
        let y = 10. + i as f32 * 120.;
        *cover = Cover::new([10., y, 990., y + if i >= 5 { 110. } else { 10. }]);
    }
    covers[5] = Cover::new([10., 220., 990., 710.]);
    let mut areas = Vec::new();
    let mut saved = 0;
    let result = split(
        &mut areas,
        &mut saved,
        [0., 0., 1000., 1000.],
        [0, 0, 1000, 1000],
        &covers,
    );
    assert!(matches!(result, Visibility::Clipped(_)));
    assert!(saved > 600_000);
    assert_eq!(
        areas.iter().copied().map(pixels).sum::<u64>() + saved,
        1_000_000
    );
}

#[test]
fn only_fully_opaque_bitmap_frames_can_hide_earlier_draws() {
    let mut plan = Plan::default();
    let image = |alpha| {
        crate::image::ImageQuad::new(
            Quad::new([0., 0., 512., 512.], [1.; 4]),
            crate::image::premultiplied_rgba([1, 1], vec![0, 0, 0, alpha]),
        )
    };
    let mut frame = image(255);
    assert!(plan.image_cover(&frame, false).is_some());
    assert!(plan.image_cover(&frame, true).is_none());
    frame.alpha = 0.5;
    assert!(plan.image_cover(&frame, false).is_none());
    assert!(plan.image_cover(&image(254), false).is_none());
    for _ in 0..32 {
        assert!(plan.image_cover(&image(255), false).is_some());
    }
    assert_eq!(plan.opacity.len(), 16);
}
