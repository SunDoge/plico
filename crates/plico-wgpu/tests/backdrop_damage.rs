use crate::prelude::*;
use crate::render_fixture::{backdrop_comparison, white_if};
use crate::scene_fixture::{BACKDROP_BLUR, fixed_liquid_glass};
use plico_wgpu::texture::color_target;

use plico_renderer::{ShaderEffectId, ShaderEffectSource};

fn pane(id: ShaderEffectId, rect: Rect, scale: f64) -> Scene {
    let body = "let c=plico_backdrop_blur(uv,3.*plico.resolution_time_scale.w); \
        return vec4f(c.rgb*vec3f(0.8,0.9,1.),c.a);";
    let source = crate::render_fixture::backdrop_shader(body)
        .with_backdrop_prefilter(Some(3.))
        .unwrap();
    place_shader(id, source, rect, scale, &[])
}
fn place_shader(
    id: ShaderEffectId,
    source: ShaderEffectSource,
    rect: Rect,
    scale: f64,
    values: &[f32],
) -> Scene {
    let effect = ShaderEffect::new(
        id,
        source,
        [rect.width() as f32, rect.height() as f32],
        scale,
        0.,
        values.into(),
    );
    let mut scene = Scene::new();
    scene.draw_shader_effect(
        effect,
        Affine::scale(scale) * Affine::translate(rect.origin().to_vec2()),
    );
    scene
}
fn tinted_group(scene: &mut Scene, scale: f64, opacity: f32, color: Color, bounds: Rect) {
    let transform = Affine::scale(scale);
    scene.push_clipped_layer(Layer::new(opacity).transform(transform), &bounds);
    scene.fill_transformed(transform, color, &bounds);
}
#[plico_test::gpu]
fn removed_ink_reaches_a_shifted_backdrop_without_repainting_the_suffix() {
    let size = [256, 160];

    let pane = pane(ShaderEffectId::new(), Rect::new(16., 18., 68., 64.), 1.);
    let (mut partial, mut full) = renderer_pair();
    for (frame, show_ink) in [false, true, false, true].into_iter().enumerate() {
        let mut scene = Scene::new();
        scene.fill_rgb([20, 60, 100], [0., 0., 256., 160.]);
        scene.clip_rect([6., 8., 90., 80.]);
        if show_ink {
            scene.fill_rgb([255, 200, 0], [33., 34., 53., 52.]);
        }
        scene.append(pane.clone());
        scene.pop_layer();
        scene.fill_rgb([130, 20, 44], [104., 0., 256., 160.]);
        partial.assert_replay(&mut full, &scene, size, [1.; 4], frame);
        if frame > 0 {
            assert!(partial.scene_damage_coverage(size) < 0.25);
            assert_eq!(partial.batch_stats().backdrop_copies, 1);
        }
    }
}

#[plico_test::gpu]
fn stable_backdrop_snapshots_reuse_textures_until_the_pool_is_trimmed() {
    for separate in [false, true] {
        let mut renderer = crate::render_fixture::fresh_renderer();
        renderer.override_paths(|o| o.separate_backdrops = separate);

        let ids = [ShaderEffectId::new(), ShaderEffectId::new()];
        let mut scene = Scene::new();
        scene.fill_rgb([70, 110, 160], [0., 0., 180., 100.]);
        for (id, x) in ids.into_iter().zip([12., 100.]) {
            scene.append(pane(id, Rect::new(x, 18., x + 64., 82.), 1.));
        }

        let expected = renderer.render_on_white(&scene, [180, 100], false);
        let first = renderer.layer_pool_stats();
        let textures = renderer.batch_stats().backdrop_textures;
        assert!(textures > 0);
        assert_eq!(first.backdrop_allocations, textures);
        assert_eq!(first.backdrop_entries as u64, textures);
        assert!(first.backdrop_bytes > 0);
        assert_eq!(first.backdrop_uniform_entries, 0);
        assert_eq!(first.backdrop_effect_uniform_entries, 2);
        assert_eq!(first.backdrop_effect_uniform_allocations, 2);

        for _ in 0..3 {
            assert_eq!(
                renderer.render_on_white(&scene, [180, 100], false),
                expected
            );
        }
        let reused = renderer.layer_pool_stats();
        assert_eq!(reused.backdrop_allocations, first.backdrop_allocations);
        assert!(reused.backdrop_reuses >= first.backdrop_reuses + textures * 3);
        assert_eq!(
            reused.backdrop_effect_uniform_allocations,
            first.backdrop_effect_uniform_allocations
        );
        assert!(reused.backdrop_effect_uniform_reuses >= first.backdrop_effect_uniform_reuses + 6);

        renderer.trim_layer_pool();
        let trimmed = renderer.layer_pool_stats();
        assert_eq!(trimmed.backdrop_entries, 0);
        assert_eq!(trimmed.backdrop_bytes, 0);
        assert_eq!(trimmed.backdrop_uniform_entries, 0);
        assert_eq!(trimmed.backdrop_effect_uniform_entries, 2);
        assert_eq!(
            renderer.render_on_white(&scene, [180, 100], false),
            expected
        );
        assert!(renderer.layer_pool_stats().backdrop_allocations > reused.backdrop_allocations);
    }
}

#[plico_test::gpu]
fn unchanged_backdrops_idle_and_unrelated_changes_do_not_resample_them() {
    let (mut partial, mut full) = renderer_pair();

    let id = ShaderEffectId::new();
    for frame in 0..8 {
        let mut scene = Scene::new();
        scene.fill_rgb([90, 120, 150], [0., 0., 320., 200.]);
        scene.fill_rect(
            if frame < 2 {
                Color::BLACK
            } else if frame % 2 == 0 {
                Color::WHITE
            } else {
                Color::BLACK
            },
            [200., 50., 204., 68.],
        );
        scene.append(pane(id, Rect::new(20., 20., 84., 84.), 1.));
        partial.assert_replay(&mut full, &scene, [320, 200], [1.; 4], frame);
        if frame > 0 {
            assert_eq!(
                partial.batch_stats().backdrop_copies,
                0,
                "unrelated change resampled glass"
            );
            assert!(partial.scene_damage_coverage([320, 200]) < 0.01);
        }
        if frame == 1 {
            assert_eq!(
                partial.batch_stats().instances,
                0,
                "identical frame must not prepare instances (offscreen readback may submit an empty pass)"
            );
        }
    }
}

#[plico_test::gpu]
fn animated_backdrops_reuse_only_clean_submitted_snapshots() {
    let size = [256, 144];
    let body = "let c = plico_backdrop_at_lod(uv, 3.); \
        return vec4f(c.r, plico.resolution_time_scale.z, c.b, c.a);";
    let source = crate::render_fixture::backdrop_shader(body)
        .with_backdrop_prefilter(Some(8.))
        .unwrap();
    let ids = [ShaderEffectId::new(), ShaderEffectId::new()];

    for separate in [false, true] {
        let (mut renderer, mut full) = renderer_pair();
        renderer.override_paths(|o| o.separate_backdrops = separate);
        for frame in 0..5 {
            let mut scene = Scene::new();
            scene.fill_rgb([128, 0, 25], [0., 0., 128., 144.]);
            scene.fill_rgb([25, 0, 194], [128., 0., 256., 144.]);
            scene.fill_rect(white_if(frame >= 2), [44., 48., 56., 74.]);
            for (id, x) in ids.into_iter().zip([48., 176.]) {
                let effect = ShaderEffect::new(
                    id,
                    source.clone(),
                    [24., 24.],
                    1.,
                    frame as f32 / 8.,
                    [].into(),
                );
                scene.draw_shader_effect(effect, Affine::translate((x, 56.)));
            }
            if frame == 4 {
                renderer.trim_layer_pool();
            }
            renderer.assert_replay(&mut full, &scene, size, [1.; 4], frame);
            let stats = renderer.batch_stats();
            let copies = [2, 0, if separate { 1 } else { 2 }, 0, 2][frame];
            assert_eq!(
                stats.backdrop_copies, copies,
                "frame {frame}, separate {separate}"
            );
            assert_eq!(stats.backdrop_mip_passes == 0, copies == 0);
        }
    }
}
#[plico_test::gpu]
fn background_and_foreground_edits_restore_the_entire_input_without_feedback_at_multiple_dpi() {
    let (mut partial, mut full) = renderer_pair();

    let id = ShaderEffectId::new();
    for scale in [1., 1.5, 2.] {
        for frame in 0..12 {
            let mut scene = Scene::new();
            scene.fill_scaled(scale, Color::from_rgb8(90, 120, 150), [0., 0., 320., 200.]);
            scene.fill_scaled(scale, white_if(frame % 3 == 0), [28., 30., 34., 78.]);
            scene.append(pane(id, Rect::new(20., 20., 100., 100.), scale));
            if frame < 11 {
                scene.fill_scaled(
                    scale,
                    Color::from_rgba8(255, 0, 0, 180),
                    [44. + frame as f64, 40., 48. + frame as f64, 65.],
                );
            }
            let size = [(320. * scale) as u32, (200. * scale) as u32];
            partial.assert_replay(&mut full, &scene, size, [1.; 4], frame);
            if frame > 0 {
                assert_eq!(
                    partial.batch_stats().backdrop_copies,
                    u64::from(frame % 3 != 2),
                    "frame {frame}, scale {scale}"
                );
                assert!(
                    partial.scene_damage_coverage(size) < 0.2,
                    "glass edit became full frame"
                );
            }
        }
    }
}
#[plico_test::gpu]
fn retained_backdrop_replays_only_dirty_foreground_rectangles() {
    let size = [256, 144];
    let (mut partial, mut full) = renderer_pair();

    let id = ShaderEffectId::new();
    for frame in 0..5 {
        let mut scene = Scene::new();
        scene.fill_rgb([96, 120, 144], [0., 0., 256., 144.]);
        scene.fill_rect(white_if(frame >= 3), [12., 20., 80., 112.]);
        scene.append(pane(id, Rect::new(12., 12., 244., 132.), 1.));
        // A backdrop draw outside the damage would erase this foreground.
        scene.fill_rgb([112, 12, 194], [52., 24., 206., 36.]);
        for (x, y) in [(36., 48.), (160., 80.)] {
            let x = x + frame as f64 * 2.;
            scene.fill_rect(Color::from_rgba8(255, 70, 12, 180), [x, y, x + 8., y + 12.]);
        }
        if frame == 4 {
            partial.trim_layer_pool();
        }
        partial.assert_replay(&mut full, &scene, size, [1.; 4], frame);
        let stats = partial.batch_stats();
        assert_eq!(full.batch_stats().backdrop_effect_pixels, 232 * 120);
        if matches!(frame, 1 | 2) {
            assert_eq!(stats.backdrop_copies, 0);
            // Two disjoint scissors cover the old and new positions with
            // the renderer's conservative AA padding.
            assert_eq!(stats.backdrop_effect_pixels, 2 * 14 * 16);
            assert!(partial.scene_damage_coverage(size) < 0.02);
        } else {
            assert_eq!(stats.backdrop_copies, 1);
            assert_eq!(stats.backdrop_effect_pixels, 232 * 120);
        }
    }
}

#[plico_test::gpu]
fn overlapping_dependency_chains_and_removed_panes_match_full_replay() {
    let (mut partial, mut full) = renderer_pair();

    let ids = [
        ShaderEffectId::new(),
        ShaderEffectId::new(),
        ShaderEffectId::new(),
    ];
    for frame in 0..16 {
        let mut scene = Scene::new();
        scene.fill_rgb([50, 100, 180], [0., 0., 400., 240.]);
        scene.fill_rect(white_if(frame % 2 != 0), [28., 30., 32., 38.]);
        for (i, id) in ids.iter().enumerate() {
            if frame > 10 && i == 1 {
                continue;
            }
            let x = 20. + i as f64 * 46.;
            let y = 20. + i as f64 * 12.;
            scene.append(pane(*id, Rect::new(x, y, x + 64., y + 64.), 1.));
        }
        partial.assert_replay(&mut full, &scene, [400, 240], [1.; 4], frame);
        if frame > 0 {
            assert!(partial.scene_damage_coverage([400, 240]) < 0.3);
        }
    }
}
#[plico_test::gpu]
fn masked_cropped_opacity_groups_do_not_read_stale_foreground_outside_the_output_clip() {
    let (mut partial, mut full) = renderer_pair();

    let id = ShaderEffectId::new();
    for scale in [1., 1.5, 2.] {
        for frame in 0..12 {
            let mut scene = Scene::new();
            scene.fill_scaled(scale, Color::from_rgb8(50, 90, 130), [0., 0., 320., 200.]);
            tinted_group(
                &mut scene,
                scale,
                0.8,
                Color::from_rgba8(100, 200, 50, 180),
                Rect::new(14., 14., 114., 110.),
            );
            scene.push_clip_layer(
                Affine::scale(scale),
                &Rect::new(30., 30., 90., 80.).to_rounded_rect(12.),
            );
            scene.append(pane(id, Rect::new(16., 16., 112., 108.), scale));
            scene.pop_layer();
            if frame % 2 == 0 {
                scene.fill_scaled(
                    scale,
                    Color::from_rgba8(220, 10, 90, 200),
                    [25., 27., 100., 35.],
                );
            }
            scene.pop_layer();
            let size = [(320. * scale) as u32, (200. * scale) as u32];
            partial.assert_replay(&mut full, &scene, size, [1.; 4], frame);
            if frame > 0 {
                assert!(partial.scene_damage_coverage(size) < 0.3);
            }
        }
    }
}

#[plico_test::gpu]
fn consecutive_groups_composite_before_the_next_backdrop_capture(mut renderer: Renderer) {
    let mut scene = Scene::new();
    let pane_bounds = Rect::new(12., 12., 84., 84.);
    scene.fill_rgb([100, 100, 100], [0., 0., 112., 96.]);
    for index in 0..2 {
        if index == 1 {
            scene.fill_rgb([200, 100, 60], [20., 34., 76., 62.]);
        }
        scene.push_clipped_layer(0.5, &pane_bounds);
        scene.append(pane(ShaderEffectId::new(), pane_bounds, 1.));
        scene.pop_layer();
    }

    let output = renderer.render_on_white(&scene, [112, 96], false);
    for (x, y, expected) in [(48, 48, [180, 95, 60, 255]), (48, 78, [81, 90, 100, 255])] {
        let offset = (y * 112 + x) * 4;
        let pixel = &output[offset..offset + 4];
        for (&actual, expected) in pixel.iter().zip(expected) {
            assert!(
                actual.abs_diff(expected) <= 1,
                "pixel ({x}, {y}): {pixel:?}"
            );
        }
    }
    assert_eq!(renderer.batch_stats().passes, 7);
}

fn blur_surface(id: ShaderEffectId, rect: Rect, scale: f64, sigma: f32) -> Scene {
    let source = ShaderEffectSource::with_backdrop(BACKDROP_BLUR, true)
        .unwrap()
        .with_backdrop_prefilter(Some(sigma))
        .unwrap();
    place_shader(id, source, rect, scale, &[sigma])
}
#[plico_test::gpu]
fn same_stage_arrays_preserve_private_uv_mips_and_interleaved_foreground_exactly() {
    let (mut batched, mut reference) = backdrop_comparison();

    let ids: Vec<_> = (0..8).map(|_| ShaderEffectId::new()).collect();
    for scale in [1., 1.5, 2.] {
        for odd in [false, true] {
            for frame in 0..4 {
                let mut scene = Scene::new();
                for x in 0..320 {
                    scene.fill_scaled(
                        scale,
                        Color::from_rgba8(
                            (x % 251) as u8,
                            ((x * 3 + frame * 31) % 253) as u8,
                            ((x * 7) % 255) as u8,
                            190,
                        ),
                        [f64::from(x), 0., f64::from(x + 1), 200.],
                    );
                }
                let w = if odd { 59. } else { 60. };
                let h = if odd { 47. } else { 48. };
                for (i, id) in ids.iter().enumerate() {
                    let x = 14. + (i % 4) as f64 * 76.;
                    let y = 20. + (i / 4) as f64 * 86.;
                    let rect = Rect::new(x, y, x + w, y + h);
                    scene.append(blur_surface(*id, rect, scale, [0., 3., 8., 6.][i % 4]));
                    // This label belongs to the already-rendered pane, and
                    // cannot change the input of later disjoint panes.
                    scene.fill_scaled(
                        scale,
                        Color::from_rgba8(255, 20, 10, 150),
                        [x + 8., y + 8., x + 20., y + 20.],
                    );
                }
                let size = [(320. * scale) as u32, (200. * scale) as u32];
                let a = batched.render_on_white(&scene, size, false);
                let b = reference.render_on_white(&scene, size, false);
                let mismatch = a.iter().zip(&b).position(|(a, b)| a != b);
                assert!(
                    mismatch.is_none(),
                    "array sampling differs at {mismatch:?}, scale {scale}, odd {odd}, frame {frame}"
                );
                // Four readers remain independent at their capture stage. The
                // foreground labels fall within later readers' declared 3σ
                // input, so those readers must snapshot after the labels.
                assert_eq!(batched.batch_stats().backdrop_shared_reads, 4);
                assert_eq!(batched.batch_stats().backdrop_textures, 6);
                assert_eq!(reference.batch_stats().backdrop_textures, 8);
                assert_eq!(batched.batch_stats().passes, 7);
                assert_eq!(reference.batch_stats().passes, 9);
                assert!(
                    batched.batch_stats().backdrop_mip_passes
                        < reference.batch_stats().backdrop_mip_passes
                );
            }
        }
    }
}
#[plico_test::gpu]
fn intervening_writes_and_overlaps_split_background_stages_instead_of_reordering() {
    let (mut batched, mut reference) = backdrop_comparison();

    let ids = [
        ShaderEffectId::new(),
        ShaderEffectId::new(),
        ShaderEffectId::new(),
    ];
    for overlap in [false, true] {
        batched.invalidate_scene_damage();
        for frame in 0..6 {
            let mut scene = Scene::new();
            scene.fill_rgb([80, 100, 200], [0., 0., 240., 160.]);
            scene.append(blur_surface(ids[0], Rect::new(10., 10., 74., 74.), 1., 8.));
            let x = if overlap { 50. } else { 90. };
            scene.fill_rect(white_if(frame % 2 == 0), [x, 10., x + 64., 74.]);
            scene.append(blur_surface(
                ids[1],
                Rect::new(x, 10., x + 64., 74.),
                1.,
                8.,
            ));
            scene.append(blur_surface(
                ids[2],
                Rect::new(164., 84., 228., 148.),
                1.,
                8.,
            ));
            batched.assert_replay(
                &mut reference,
                &scene,
                [240, 160],
                [1.; 4],
                (overlap, frame),
            );
            if frame == 0 {
                let shared = if overlap { 2 } else { 0 };
                assert_eq!(
                    batched.batch_stats().backdrop_shared_reads,
                    shared,
                    "only a third pane whose 3σ input misses intervening writes may share"
                );
                assert_eq!(
                    batched.batch_stats().backdrop_textures,
                    if overlap { 2 } else { 3 },
                    "the dependent pane requires its own snapshot"
                );
            } else {
                assert_eq!(
                    batched.batch_stats().backdrop_shared_reads,
                    0,
                    "unchanged independent panes must be skipped"
                );
            }
        }
    }
}

#[plico_test::gpu]
fn grouped_arrays_inside_cropped_opacity_and_distinct_masks_match_separate_snapshots() {
    let (mut batched, mut reference) = backdrop_comparison();

    let ids = [ShaderEffectId::new(), ShaderEffectId::new()];
    for scale in [1., 1.5, 2.] {
        for frame in 0..4 {
            let mut scene = Scene::new();
            scene.fill_scaled(scale, Color::from_rgb8(100, 130, 160), [0., 0., 320., 180.]);
            tinted_group(
                &mut scene,
                scale,
                0.7,
                Color::from_rgba8(80, 200, 40, 180),
                Rect::new(14., 14., 280., 130.),
            );
            for (i, id) in ids.iter().enumerate() {
                let x = 22. + i as f64 * 138.;
                let rect = Rect::new(x, 24., x + 96., 104.);
                scene.push_clip_layer(
                    Affine::scale(scale),
                    &Rect::new(x + 2., 26., x + 92., 100.).to_rounded_rect(10. + i as f64 * 8.),
                );
                scene.append(blur_surface(*id, rect, scale, 4. + frame as f32));
                scene.pop_layer();
                scene.fill_scaled(scale, Color::BLACK, [x + 10., 40., x + 16., 65.]);
            }
            scene.pop_layer();
            let size = [(320. * scale) as u32, (180. * scale) as u32];
            batched.assert_replay(&mut reference, &scene, size, [1.; 4], (scale, frame));
            assert_eq!(batched.batch_stats().backdrop_shared_reads, 2);
        }
    }
}

#[plico_test::gpu]
fn sparse_damage_can_change_array_members_without_retaining_old_slice_contents() {
    let (mut batched, mut reference) = backdrop_comparison();

    let ids: Vec<_> = (0..4).map(|_| ShaderEffectId::new()).collect();
    for scale in [1., 1.5, 2.] {
        for frame in 0..24 {
            let mut scene = Scene::new();
            scene.fill_scaled(scale, Color::from_rgb8(90, 130, 180), [0., 0., 400., 160.]);
            for i in 0..4 {
                let x = 16. + i as f64 * 90.;
                scene.fill_scaled(
                    scale,
                    if i == (frame / 2) % 4 {
                        Color::from_rgb8((frame * 11) as u8, 200, 40)
                    } else {
                        Color::BLACK
                    },
                    [x + 22., 36., x + 26., 48.],
                );
            }
            for (i, id) in ids.iter().enumerate() {
                let x = 16. + i as f64 * 90.;
                scene.append(blur_surface(
                    *id,
                    Rect::new(x, 20., x + 64., 84.),
                    scale,
                    8.,
                ));
            }
            let x = 16. + ((frame / 3) % 4) as f64 * 90.;
            scene.fill_scaled(scale, white_if(frame % 2 == 0), [x + 9., 40., x + 12., 58.]);
            let size = [(400. * scale) as u32, (160. * scale) as u32];
            batched.assert_replay(&mut reference, &scene, size, [1.; 4], (scale, frame));
            if frame > 0 {
                assert!(batched.scene_damage_coverage(size) < 1.);
            }
        }
    }
}

#[plico_test::gpu]
fn retained_liquid_glass_foreground_reuses_its_snapshot(mut renderer: Renderer) {
    let size = [1280, 720];
    let gpu = renderer.external_gpu_context();
    let target = color_target(
        &gpu.device,
        "Retained glass foreground",
        size,
        wgpu::TextureFormat::Rgba8Unorm,
    );
    let view = target.create_view(&Default::default());

    let source = fixed_liquid_glass();

    let effect = crate::render_fixture::static_effect(source, [1180., 640.]);
    let mut base = Scene::new();
    base.fill_rect(Color::WHITE, [0., 0., 640., 720.]);
    base.draw_shader_effect(effect, Affine::translate((50., 40.)));
    let scenes = [0., 4.].map(|offset| {
        let mut scene = base.clone();
        for (x, y) in [(156., 152.), (960., 520.)] {
            scene.fill_rect(
                Color::from_rgba8(240, 60, 38, 180),
                [x + offset, y, x + offset + 8., y + 12.],
            );
        }
        scene
    });

    for (frame, scene) in scenes.iter().cycle().take(4).enumerate() {
        assert!(
            renderer
                .render_scene_to_view(
                    scene,
                    size,
                    [0.1, 0.2, 0.3, 1.],
                    true,
                    &view,
                    wgpu::TextureFormat::Rgba8Unorm,
                )
                .unwrap()
        );
        if frame > 0 {
            let stats = renderer.batch_stats();
            assert_eq!(stats.backdrop_copies, 0);
            assert!(stats.backdrop_effect_pixels > 0);
        }
    }
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
}

#[plico_test::gpu]
fn batched_capture_never_includes_offscreen_future_members_at_aa_boundaries() {
    let (mut batched, mut reference) = backdrop_comparison();

    let ids: Vec<_> = (0..8).map(|_| ShaderEffectId::new()).collect();
    let positions = [
        (10., 10.),
        (90., 10.),
        (320.5, 10.),
        (-64.5, 10.),
        (10., 160.5),
        (10., -64.5),
        (320., 10.),
        (10., 160.),
    ];
    let mut scene = Scene::new();
    scene.fill_rgb([80, 120, 160], [0., 0., 320., 160.]);
    for (i, (x, y)) in positions.into_iter().enumerate() {
        scene.append(blur_surface(
            ids[i],
            Rect::new(x, y, x + 64., y + 64.),
            1.,
            8.,
        ));
    }
    let a = batched.render_on_white(&scene, [320, 160], false);
    let b = reference.render_on_white(&scene, [320, 160], false);
    assert!(a == b);
    assert_eq!(batched.batch_stats().backdrop_copies, 2);
    // The two visible surfaces overlap through their 3σ backdrop reach, so
    // the later surface must observe the earlier one instead of being captured
    // early with it. Fully offscreen candidates still never enter a group.
    assert_eq!(batched.batch_stats().backdrop_shared_reads, 0);
}
