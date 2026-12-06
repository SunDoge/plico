use std::sync::Arc;
use std::time::Instant;

use peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};
use plico_wgpu::{Draw, Quad, Renderer, image::ImageQuad};

fn photo() -> ImageData {
    const SIDE: u32 = 896;
    let pixels: Vec<_> = (0..SIDE * SIDE)
        .flat_map(|i| [(i / SIDE) as u8, i as u8, 195, 255])
        .collect();
    ImageData {
        data: Blob::new(Arc::new(pixels)),
        width: SIDE,
        height: SIDE,
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
    }
}

#[test]
#[ignore = "manual image upload and GPU completion benchmark"]
fn profile_magnified_image_upload() {
    profile_magnified_upload([0., 0., 1., 1.]);
}

#[test]
#[ignore = "manual cropped image upload and GPU completion benchmark"]
fn profile_magnified_cropped_image_upload() {
    profile_magnified_upload([0.25, 0.125, 0.5, 0.75]);
}

fn profile_target(device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("image mip demand benchmark"),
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
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    target.create_view(&Default::default())
}

fn profile_magnified_upload(uv: [f32; 4]) {
    let size = [1024, 1024];
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let target = profile_target(&gpu.device, size);
    let image = photo();
    let mut submit = Vec::new();
    let mut complete = Vec::new();
    let mut buffers = 0;
    for frame in 0..51 {
        let mut source = image.clone();
        source.data = Blob::new(Arc::new(image.data.data().to_vec()));
        let mut draw = ImageQuad::new(Quad::new([0., 0., 1024., 1024.], [1.; 4]), source);
        draw.uv = uv;
        let start = Instant::now();
        renderer
            .render_to_view(&[Draw::Image(&draw)], size, [0.; 4], 0., &target, format)
            .unwrap();
        let submitted = start.elapsed();
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let finished = start.elapsed();
        if frame >= 10 {
            submit.push(submitted);
            complete.push(finished);
            buffers = renderer.frame_budget().command_buffers;
        }
    }
    submit.sort_unstable();
    complete.sort_unstable();
    eprintln!(
        "adapter={}, buffers={buffers}, n={}, p50 submit={:.3?}, complete={:.3?}",
        renderer.adapter_info().name,
        submit.len(),
        submit[submit.len() / 2],
        complete[complete.len() / 2]
    );
}

#[test]
#[ignore = "manual cold texture binding benchmark on a wgpu adapter"]
fn profile_cold_image_bindings() {
    profile_cold_bindings(false);
}

#[test]
#[ignore = "manual texture cache pressure benchmark on a wgpu adapter"]
fn profile_cold_image_bindings_at_capacity() {
    profile_cold_bindings(true);
}

fn profile_images(count: usize, width: u32, height: u32) -> Vec<ImageQuad> {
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
                ImageData {
                    data: Blob::new(Arc::new(
                        [index as u8, 100, 160, 255].repeat((width * height) as usize),
                    )),
                    format: ImageFormat::Rgba8,
                    alpha_type: ImageAlphaType::AlphaPremultiplied,
                    width,
                    height,
                },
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

fn profile_cold_bindings(at_capacity: bool) {
    let size = [1024, 768];
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let target = profile_target(&gpu.device, size);
    let count = if at_capacity { 96 } else { 192 };
    let first = profile_images(count, 48, 48);
    let second = if at_capacity {
        profile_images(count, 49, 48)
    } else {
        Vec::new()
    };
    let first: Vec<_> = first.iter().map(Draw::Image).collect();
    let second: Vec<_> = second.iter().map(Draw::Image).collect();
    let large = if at_capacity {
        profile_images(200, 512, 257)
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
    let mut samples = Vec::new();
    for index in 0..80 {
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
        if index >= 10 {
            samples.push(renderer.frame_budget().prepare_ms);
        }
    }
    samples.sort_by(f64::total_cmp);
    eprintln!(
        "adapter={}, bindings={}, prepare_ms p50={:.3} p95={:.3}",
        renderer.adapter_info().name,
        count,
        samples[samples.len() / 2],
        samples[samples.len() * 95 / 100],
    );
}

#[test]
#[ignore = "requires a working wgpu adapter with storage mip generation"]
fn native_size_and_magnification_defer_mips_until_the_same_bitmap_is_minified() {
    let source = photo();
    let draw = |rect| {
        let mut image = ImageQuad::new(Quad::new(rect, [1.; 4]), source.clone());
        image.quality = peniko::ImageQuality::High;
        image
    };
    let minified = draw([0., 0., 96., 96.]);
    let size = [128, 128];
    let background = [0.; 4];
    let mut eager = pollster::block_on(Renderer::new()).unwrap();
    let expected_minified = eager
        .render_items(&[Draw::Image(&minified)], size, background, 0.)
        .unwrap();
    assert_eq!(eager.frame_budget().command_buffers, 2);
    for (side, uv) in [
        (source.width as f32, [0., 0., 1., 1.]),
        (1024., [0., 0., 1., 1.]),
        (400., [0.25, 0.125, 0.375, 0.25]),
        (400., [0.625, 0.125, -0.375, 0.25]),
    ] {
        let mut first = draw([0., 0., side, side]);
        first.uv = uv;
        let expected = eager
            .render_items(&[Draw::Image(&first)], size, background, 0.)
            .unwrap();
        let mut deferred = pollster::block_on(Renderer::new()).unwrap();
        let actual = deferred
            .render_items(&[Draw::Image(&first)], size, background, 0.)
            .unwrap();
        assert_eq!(deferred.frame_budget().command_buffers, 1);
        assert_eq!(actual, expected);
        let uploads = deferred.image_cache_stats().2;

        let actual_minified = deferred
            .render_items(&[Draw::Image(&minified)], size, background, 0.)
            .unwrap();
        assert_eq!(deferred.frame_budget().command_buffers, 2);
        assert_eq!(deferred.image_cache_stats().2, uploads);
        assert_eq!(actual_minified, expected_minified);
        let warmed = deferred
            .render_items(&[Draw::Image(&minified)], size, background, 0.)
            .unwrap();
        assert_eq!(deferred.frame_budget().command_buffers, 1);
        assert_eq!(warmed, expected_minified);
    }

    let mut fractional = pollster::block_on(Renderer::new()).unwrap();
    let fractional_image = draw([0.25, 0., source.width as f32, source.height as f32]);
    fractional
        .render_items(&[Draw::Image(&fractional_image)], size, background, 0.)
        .unwrap();
    assert_eq!(fractional.frame_budget().command_buffers, 2);

    let mut one_axis = pollster::block_on(Renderer::new()).unwrap();
    let mut cropped = draw([0., 0., 400., 96.]);
    cropped.uv = [0.25, 0.125, 0.375, 0.25];
    one_axis
        .render_items(&[Draw::Image(&cropped)], size, background, 0.)
        .unwrap();
    assert_eq!(one_axis.frame_budget().command_buffers, 2);
}

#[test]
#[ignore = "requires a working wgpu adapter with storage mip generation"]
fn adjacent_images_keep_independent_sampling_requests() {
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
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let together = renderer.render_items(&draws, size, bg, 0.).unwrap();
    assert_eq!(renderer.frame_budget().command_buffers, 2);
    assert_eq!(renderer.image_cache_stats().2, 1);

    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    for (draw, x) in draws.into_iter().zip([0, 64, 128]) {
        let separate = reference.render_items(&[draw], size, bg, 0.).unwrap();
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
