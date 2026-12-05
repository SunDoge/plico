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
    let size = [1024, 1024];
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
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
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = target.create_view(&Default::default());
    let image = photo();
    let mut submit = Vec::new();
    let mut complete = Vec::new();
    let mut buffers = 0;
    for frame in 0..51 {
        let mut source = image.clone();
        source.data = Blob::new(Arc::new(image.data.data().to_vec()));
        let draw = ImageQuad::new(Quad::new([0., 0., 1024., 1024.], [1.; 4]), source);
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
#[ignore = "requires a working wgpu adapter with storage mip generation"]
fn magnification_defers_mips_until_the_same_bitmap_is_minified() {
    let source = photo();
    let mut magnified = ImageQuad::new(Quad::new([0., 0., 1024., 1024.], [1.; 4]), source.clone());
    magnified.quality = peniko::ImageQuality::High;
    let mut minified = ImageQuad::new(Quad::new([0., 0., 96., 96.], [1.; 4]), source);
    minified.quality = magnified.quality;
    let size = [128, 128];
    let background = [0.; 4];
    let mut eager = pollster::block_on(Renderer::new()).unwrap();
    let expected_minified = eager
        .render_items(&[Draw::Image(&minified)], size, background, 0.)
        .unwrap();
    assert_eq!(eager.frame_budget().command_buffers, 2);
    let expected_magnified = eager
        .render_items(&[Draw::Image(&magnified)], size, background, 0.)
        .unwrap();

    let mut deferred = pollster::block_on(Renderer::new()).unwrap();
    let actual_magnified = deferred
        .render_items(&[Draw::Image(&magnified)], size, background, 0.)
        .unwrap();
    assert_eq!(deferred.frame_budget().command_buffers, 1);
    assert!(actual_magnified == expected_magnified);
    let uploads = deferred.image_cache_stats().2;

    let actual_minified = deferred
        .render_items(&[Draw::Image(&minified)], size, background, 0.)
        .unwrap();
    assert_eq!(deferred.frame_budget().command_buffers, 2);
    assert_eq!(deferred.image_cache_stats().2, uploads);
    assert!(actual_minified == expected_minified);
    let warmed = deferred
        .render_items(&[Draw::Image(&minified)], size, background, 0.)
        .unwrap();
    assert_eq!(deferred.frame_budget().command_buffers, 1);
    assert!(warmed == expected_minified);
}
