use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use plico_renderer::Scene;
use plico_wgpu::{Draw, Quad, Renderer, image::ImageQuad};
use std::sync::Arc;
fn image(rgba: [u8; 4]) -> ImageData {
    ImageData {
        data: Blob::new(Arc::new(rgba.to_vec())),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
        width: 1,
        height: 1,
    }
}

#[test]
#[ignore = "manual CPU command encoding benchmark with a working wgpu adapter"]
fn profile_alternating_bitmap_bindings() {
    profile_bitmap_bindings(false);
}

#[test]
#[ignore = "manual CPU image preparation benchmark with a working wgpu adapter"]
fn profile_bitmap_bindings_separated_by_fills() {
    profile_bitmap_bindings(true);
}

fn profile_bitmap_bindings(interleaved_fills: bool) {
    let size = [1024, 768];
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bitmap binding profile target"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        #[cfg(not(plico_wgpu_30))]
        texture_binding_view_dimension: None,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let palette = [image([172, 22, 40, 255]), image([17, 67, 212, 255])];
    let images: Vec<_> = (0..768)
        .map(|i| {
            let quad = Quad::new(
                [(i % 32 * 32) as f32, (i / 32 * 32) as f32, 30., 30.],
                [1.; 4],
            );
            let source = if interleaved_fills {
                0
            } else {
                i % palette.len()
            };
            ImageQuad::new(quad, palette[source].clone())
        })
        .collect();
    let fills: Vec<_> = images
        .iter()
        .map(|image| Quad::new(image.quad.rect, [0., 0., 0., 0.25]))
        .collect();
    let draws: Vec<_> = if interleaved_fills {
        images
            .iter()
            .zip(&fills)
            .flat_map(|(image, fill)| [Draw::Image(image), Draw::Quad(fill)])
            .collect()
    } else {
        images.iter().map(Draw::Image).collect()
    };
    let mut samples = Vec::new();
    let mut preparations = Vec::new();
    for index in 0..220 {
        renderer
            .render_to_view(&draws, size, [0.; 4], 0., &view, format)
            .unwrap();
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        if index >= 20 {
            assert_eq!(
                renderer.batch_stats().draw_calls,
                if interleaved_fills { 1 } else { 768 }
            );
            samples.push(renderer.frame_budget().encode_ms * 1_000.);
            preparations.push(renderer.frame_budget().prepare_ms * 1_000.);
        }
    }
    samples.sort_by(f64::total_cmp);
    preparations.sort_by(f64::total_cmp);
    eprintln!(
        "adapter={}, encode_us p50={:.3} p95={:.3}, prepare_us p50={:.3} p95={:.3}, cache_hits={}",
        renderer.adapter_info().name,
        samples[100],
        samples[190],
        preparations[100],
        preparations[190],
        renderer.image_cache_stats().3,
    );
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn adjacent_identical_image_bindings_use_one_ordered_draw_call() {
    let brush = ImageBrush::new(image([255, 0, 0, 255]));
    let mut scene = Scene::new();
    for x in 0..100 {
        scene.draw_image((&brush).into(), kurbo::Affine::translate((x as f64, 0.)));
    }
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let pixels = renderer
        .render_scene(&scene, [100, 1], [0.; 4], false)
        .unwrap();
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [255, 0, 0, 255])
    );
    let stats = renderer.batch_stats();
    assert_eq!(stats.instances, 100);
    assert_eq!(stats.draw_calls, 1);
    assert_eq!(stats.passes, 1);
    assert_eq!(renderer.image_cache_stats().2, 1);
    // Registry reuse must not leave stale slots on another frame.
    assert_eq!(
        pixels,
        renderer
            .render_scene(&scene, [100, 1], [0.; 4], false)
            .unwrap()
    );
    assert_eq!(renderer.batch_stats().draw_calls, 1);
}
#[test]
#[ignore = "requires a working wgpu adapter"]
fn batching_never_sorts_transparent_images_or_collapses_instance_blending() {
    let red = ImageQuad::new(
        Quad::new([0., 0., 8., 8.], [1.; 4]),
        image([128, 0, 0, 128]),
    );
    let blue = ImageQuad::new(
        Quad::new([0., 0., 8., 8.], [1.; 4]),
        image([0, 0, 128, 128]),
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mixed = renderer
        .render_items(
            &[Draw::Image(&red), Draw::Image(&blue), Draw::Image(&red)],
            [8, 8],
            [0.; 4],
            0.,
        )
        .unwrap();
    assert_eq!(
        renderer.batch_stats().draw_calls,
        3,
        "nonadjacent images were reordered"
    );
    assert_eq!(renderer.image_cache_stats().3, 1);
    for pixel in mixed.as_chunks::<4>().0 {
        for (a, b) in pixel.iter().zip([160, 0, 64, 224]) {
            assert!(a.abs_diff(b) <= 1);
        }
    }
    let repeated = renderer
        .render_items(&[Draw::Image(&red); 3], [8, 8], [0.; 4], 0.)
        .unwrap();
    assert_eq!(renderer.batch_stats().draw_calls, 1);
    for pixel in repeated.as_chunks::<4>().0 {
        for (a, b) in pixel.iter().zip([224, 0, 0, 224]) {
            assert!(a.abs_diff(b) <= 1);
        }
    }
}
#[test]
#[ignore = "requires a working wgpu adapter"]
fn plain_geometry_shares_an_image_batch_in_painter_order() {
    let rect = [0., 0., 8., 8.];
    let top = ImageQuad::new(Quad::new(rect, [1.; 4]), image([128, 0, 0, 128]));
    let bottom = Quad::new(rect, [0., 0., 1., 0.5]);
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let pixels = renderer
        .render_items(
            &[Draw::Image(&top), Draw::Quad(&bottom), Draw::Image(&top)],
            [8, 8],
            [0.; 4],
            0.,
        )
        .unwrap();
    assert_eq!(renderer.batch_stats().draw_calls, 1);
    assert_eq!(renderer.image_cache_stats().3, 0);
    for pixel in pixels.as_chunks::<4>().0 {
        for (actual, expected) in pixel.iter().zip([160, 0, 64, 224]) {
            assert!(actual.abs_diff(expected) <= 1);
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn layer_local_slot_maps_cannot_alias_parent_bindings() {
    use kurbo::{Affine, Rect};
    let red = ImageBrush::new(image([255, 0, 0, 255]));
    let blue = ImageBrush::new(image([0, 0, 255, 255]));
    let mut scene = Scene::new();
    scene.draw_image((&red).into(), Affine::scale(8.));
    scene.push_layer(
        peniko::BlendMode::default(),
        0.5,
        Affine::IDENTITY,
        &Rect::new(8., 0., 16., 8.),
        None,
    );
    for _ in 0..2 {
        scene.draw_image(
            (&blue).into(),
            Affine::translate((8., 0.)) * Affine::scale(8.),
        );
    }
    scene.pop_layer();
    scene.draw_image(
        (&blue).into(),
        Affine::translate((16., 0.)) * Affine::scale(8.),
    );
    scene.draw_image(
        (&red).into(),
        Affine::translate((24., 0.)) * Affine::scale(8.),
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for frame in 0..3 {
        let pixels = renderer
            .render_scene(&scene, [32, 8], [0.; 4], false)
            .unwrap();
        for y in 0..8 {
            for x in 0..32 {
                let expected = if (8..16).contains(&x) {
                    [0, 0, 128, 128]
                } else if (16..24).contains(&x) {
                    [0, 0, 255, 255]
                } else {
                    [255, 0, 0, 255]
                };
                let p = &pixels[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4];
                for (a, b) in p.iter().zip(expected) {
                    assert!(a.abs_diff(b) <= 1);
                }
            }
        }
        let stats = renderer.batch_stats();
        let cold = frame == 0;
        assert_eq!(stats.passes, if cold { 2 } else { 1 });
        assert_eq!(stats.instances, if cold { 6 } else { 4 });
        assert_eq!(stats.draw_calls, if cold { 5 } else { 4 });
    }
    renderer.trim_layer_pool();
    renderer
        .render_scene(&scene, [32, 8], [0.; 4], false)
        .unwrap();
    assert_eq!(renderer.batch_stats().draw_calls, 5);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn small_masks_share_one_binding_and_keep_independent_coverage() {
    use plico_wgpu::mask::CoverageMask;
    let half = image([128, 128, 128, 128]);
    let left = CoverageMask {
        image: half.clone(),
        rect: [0., 0., 1., 1.],
    };
    let middle = CoverageMask {
        image: half,
        rect: [1., 0., 1., 1.],
    };
    let opaque = CoverageMask {
        image: image([255; 4]),
        rect: [2., 0., 1., 1.],
    };
    let source = image([255, 0, 0, 255]);
    let red = ImageQuad::new(Quad::new([0., 0., 4., 1.], [1.; 4]), source.clone());
    let last = ImageQuad::new(Quad::new([3., 0., 1., 1.], [1.; 4]), source);
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let pixels = renderer
        .render_items(
            &[
                Draw::SetMask(&left),
                Draw::Image(&red),
                Draw::SetMask(&middle),
                Draw::Image(&red),
                Draw::SetMask(&opaque),
                Draw::Image(&red),
                Draw::ResetMask,
                Draw::Image(&last),
            ],
            [4, 1],
            [0.; 4],
            0.,
        )
        .unwrap();
    assert_eq!(
        pixels,
        [
            128, 0, 0, 128, 128, 0, 0, 128, 255, 0, 0, 255, 255, 0, 0, 255
        ]
    );
    assert_eq!(renderer.batch_stats().draw_calls, 2);
    assert_eq!(renderer.batch_stats().instances, 4);
    assert_eq!(renderer.image_cache_stats().2, 2);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn transient_masks_do_not_displace_a_reused_clip() {
    use plico_wgpu::mask::CoverageMask;
    let mask = |x: f32, alpha| CoverageMask {
        rect: [x, 0., 80., 80.],
        image: ImageData {
            data: Blob::new(Arc::new(vec![alpha; 80 * 80 * 4])),
            width: 80,
            height: 80,
            ..image([alpha; 4])
        },
    };
    let stable = mask(0., 192);
    let fill = Quad::new([0., 0., 160., 80.], [1.; 4]);
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let expired = mask(80., 64);
    renderer
        .render_items(
            &[
                Draw::SetMask(&expired),
                Draw::Quad(&fill),
                Draw::SetMask(&stable),
                Draw::Quad(&fill),
            ],
            [160, 80],
            [0.; 4],
            0.,
        )
        .unwrap();
    let uploads = renderer.image_cache_stats().2;
    let pixels = renderer
        .render_items(
            &[
                Draw::SetMask(&stable),
                Draw::Quad(&fill),
                Draw::SetMask(&expired),
                Draw::Quad(&fill),
            ],
            [160, 80],
            [0.; 4],
            0.,
        )
        .unwrap();
    assert_eq!(renderer.image_cache_stats().2, uploads);
    assert_eq!(&pixels[..4], &[192; 4]);
    assert_eq!(&pixels[80 * 4..81 * 4], &[64; 4]);
    for alpha in 1..=64 {
        let changing = mask(80., alpha);
        let pixels = renderer
            .render_items(
                &[
                    Draw::SetMask(&stable),
                    Draw::Quad(&fill),
                    Draw::SetMask(&changing),
                    Draw::Quad(&fill),
                ],
                [160, 80],
                [0.; 4],
                0.,
            )
            .unwrap();
        assert_eq!(&pixels[..4], &[192; 4]);
        assert_eq!(&pixels[80 * 4..81 * 4], &[alpha; 4]);
    }
    assert_eq!(renderer.image_binding_stats(), (1, 1));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn separate_damage_regions_do_not_replay_unrelated_image_batches() {
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1., 1.25, 2.] {
        let size = [(160. * scale) as u32, (48. * scale) as u32];
        partial.invalidate_scene_damage();
        for frame in 0..5u8 {
            let mut scene = Scene::new();
            for (i, x) in [4., 64., 124.].into_iter().enumerate() {
                let brush = ImageBrush::new(image([40 + frame * 20, 60 + i as u8 * 30, 180, 200]));
                scene.draw_image(
                    (&brush).into(),
                    kurbo::Affine::scale(scale)
                        * kurbo::Affine::translate((x, 8.))
                        * kurbo::Affine::scale(16.),
                );
            }
            let actual = partial.render_scene(&scene, size, [1.; 4], true).unwrap();
            let expected = full.render_scene(&scene, size, [1.; 4], false).unwrap();
            assert!(
                actual == expected,
                "batch replay mismatch: frame={frame}, scale={scale}"
            );
            if frame > 0 {
                assert!(partial.scene_damage_coverage(size) < 0.5);
                assert_eq!(partial.batch_stats().clears, 3);
                assert_eq!(
                    partial.batch_stats().draw_calls,
                    3,
                    "each image only meets its own damage rectangle"
                );
            }
        }
    }
}
