use crate::image_fixture::rgba8_image;
use crate::prelude::*;
use plico_wgpu::{image::ImageQuad, texture::color_target};

use peniko::{ImageAlphaType, ImageData};

fn photo() -> ImageData {
    const SIDE: u32 = 896;
    let pixels: Vec<_> = (0..SIDE * SIDE)
        .flat_map(|i| [(i / SIDE) as u8, i as u8, 195, 255])
        .collect();
    rgba8_image([SIDE, SIDE], ImageAlphaType::AlphaPremultiplied, pixels)
}

#[plico_test::gpu]
fn fresh_texture_bindings_after_cache_trim() {
    assert_cold_bindings(false);
}

#[plico_test::gpu]
fn binding_pressure_keeps_large_textures_resident() {
    assert_cold_bindings(true);
}

fn binding_images(count: usize, width: u32, height: u32) -> Vec<ImageQuad> {
    (0..count)
        .map(|index| {
            let step_y = if width > 256 { 48 } else { 64 };
            let mut image = ImageQuad::new(
                Quad::new(
                    [
                        (index % 16 * 64) as f32,
                        (index / 16 * step_y) as f32,
                        64.,
                        64.,
                    ],
                    [1.; 4],
                ),
                rgba8_image(
                    [width, height],
                    ImageAlphaType::AlphaPremultiplied,
                    [index as u8, 100, 160, 255].repeat((width * height) as usize),
                ),
            );
            if width > 256 {
                // Keep the allocation just above the count policy's small
                // texture threshold without requesting a mip chain.
                image.quality = peniko::ImageQuality::Low;
                image.uv = [0., 0., 0.99, 0.99];
            }
            image
        })
        .collect()
}

fn assert_cold_bindings(at_capacity: bool) {
    let size = [1024, 768];
    let mut renderer = crate::render_fixture::fresh_renderer();
    let gpu = renderer.external_gpu_context();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = color_target(&gpu.device, "image binding test target", size, format)
        .create_view(&Default::default());
    let count = if at_capacity { 96 } else { 192 };
    let first = binding_images(count, 48, 48);
    let second = if at_capacity {
        binding_images(count, 49, 48)
    } else {
        Vec::new()
    };
    let first: Vec<_> = first.iter().map(Draw::Image).collect();
    let second: Vec<_> = second.iter().map(Draw::Image).collect();
    let large = if at_capacity {
        binding_images(200, 512, 257)
    } else {
        Vec::new()
    };
    if at_capacity {
        renderer
            .render_to_view(
                &large.iter().map(Draw::Image).collect::<Vec<_>>(),
                size,
                [0.; 4],
                0.,
                &target,
                wgpu::TextureFormat::Rgba8Unorm,
            )
            .unwrap();
    }
    for index in 0..2 {
        if !at_capacity {
            renderer.trim_image_cache();
        }
        let items = if at_capacity && index % 2 != 0 {
            &second
        } else {
            &first
        };
        let before = renderer.image_binding_stats().1;
        renderer
            .render_to_view(
                items,
                size,
                [0.; 4],
                0.,
                &target,
                wgpu::TextureFormat::Rgba8Unorm,
            )
            .unwrap();
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        assert_eq!(renderer.image_binding_stats().1 - before, count as u64);
        if at_capacity {
            let (entries, bytes, _, _) = renderer.image_cache_stats();
            assert_eq!(entries, 256);
            let width = if index % 2 == 0 { 48 } else { 49 };
            assert_eq!(bytes, 200 * 512 * 257 * 4 + 56 * width * 48 * 4);
        }
    }
}

#[plico_test::gpu("requires a working wgpu adapter with storage mip generation")]
fn native_size_and_magnification_defer_mips_until_the_same_bitmap_is_minified(mut eager: Renderer) {
    let source = photo();
    let draw = |rect| {
        let mut image = ImageQuad::new(Quad::new(rect, [1.; 4]), source.clone());
        image.quality = peniko::ImageQuality::High;
        image
    };
    let minified = draw([0., 0., 96., 96.]);
    let size = [128, 128];
    let background = [0.; 4];
    let expected_minified = eager.render_draws(&[Draw::Image(&minified)], size, background);
    assert_eq!(eager.frame_budget().command_buffers, 2);
    for (side, uv) in [
        (source.width as f32, [0., 0., 1., 1.]),
        (1024., [0., 0., 1., 1.]),
        (400., [0.25, 0.125, 0.375, 0.25]),
        (400., [0.625, 0.125, -0.375, 0.25]),
    ] {
        let mut first = draw([0., 0., side, side]);
        first.uv = uv;
        let expected = eager.render_draws(&[Draw::Image(&first)], size, background);
        let mut deferred = crate::render_fixture::fresh_renderer();
        let actual = deferred.render_draws(&[Draw::Image(&first)], size, background);
        assert_eq!(deferred.frame_budget().command_buffers, 1);
        assert_pixels!(actual, expected, 0);
        let uploads = deferred.image_uploads();

        let actual_minified = deferred.render_draws(&[Draw::Image(&minified)], size, background);
        assert_eq!(deferred.frame_budget().command_buffers, 2);
        assert_eq!(deferred.image_uploads(), uploads);
        assert_eq!(actual_minified, expected_minified);
        let warmed = deferred.render_draws(&[Draw::Image(&minified)], size, background);
        assert_eq!(deferred.frame_budget().command_buffers, 1);
        assert_eq!(warmed, expected_minified);
    }

    let mut fractional = crate::render_fixture::fresh_renderer();
    let fractional_image = draw([0.25, 0., source.width as f32, source.height as f32]);
    fractional.render_draws(&[Draw::Image(&fractional_image)], size, background);
    assert_eq!(fractional.frame_budget().command_buffers, 2);

    let mut one_axis = crate::render_fixture::fresh_renderer();
    let mut cropped = draw([0., 0., 400., 96.]);
    cropped.uv = [0.25, 0.125, 0.375, 0.25];
    one_axis.render_draws(&[Draw::Image(&cropped)], size, background);
    assert_eq!(one_axis.frame_budget().command_buffers, 2);
}

#[plico_test::gpu("requires a working wgpu adapter with storage mip generation")]
fn adjacent_images_keep_independent_sampling_requests(mut renderer: Renderer) {
    const WIDTH: usize = 192;
    let source = photo();
    let side = source.width as f32;
    let draw = |rect, quality| {
        let mut image = ImageQuad::new(Quad::new(rect, [1.; 4]), source.clone());
        image.quality = quality;
        image
    };
    let mut native = draw([0., 0., side, side], peniko::ImageQuality::High);
    native.quad.clip = Some([0., 0., 48., 96.]);
    let filtered = draw([64., 0., 40., 40.], peniko::ImageQuality::High);
    let nearest = draw([128., 0., 40., 40.], peniko::ImageQuality::Low);
    let draws = [
        Draw::Image(&native),
        Draw::Image(&filtered),
        Draw::Image(&nearest),
    ];
    let size = [WIDTH as u32, 96];
    let bg = [0.; 4];
    let together = renderer.render_draws(&draws, size, bg);
    assert_eq!(renderer.frame_budget().command_buffers, 2);
    assert_eq!(renderer.image_uploads(), 1);

    let mut reference = crate::render_fixture::fresh_renderer();
    for (draw, x) in draws.into_iter().zip([0, 64, 128]) {
        let separate = reference.render_draws(&[draw], size, bg);
        for (actual, expected) in together
            .as_chunks::<{ WIDTH * 4 }>()
            .0
            .iter()
            .zip(separate.as_chunks::<{ WIDTH * 4 }>().0)
        {
            assert_eq!(&actual[x * 4..(x + 48) * 4], &expected[x * 4..(x + 48) * 4]);
        }
    }
}
