use super::Renderer;
use crate::image::ImageSampling;
use peniko::{Extend, ImageAlphaType, ImageData, ImageFormat, ImageQuality};
use std::sync::Arc;

fn source() -> ImageData {
    ImageData {
        data: peniko::Blob::new(Arc::new(vec![255; 4])),
        width: 1,
        height: 1,
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
    }
}

fn upload(renderer: &mut Renderer, image: &ImageData) {
    renderer
        .images
        .get(
            &renderer.device,
            &renderer.queue,
            &renderer.atlas_texture.layout,
            image,
            ImageSampling {
                quality: ImageQuality::Low,
                extend: [Extend::Pad; 2],
                mipmaps: false,
                sample_mips: false,
            },
        )
        .unwrap();
}

#[test]
#[ignore = "manual CPU image-cache housekeeping benchmark; requires a wgpu adapter"]
fn profile_image_liveness_scan() {
    use std::time::Instant;
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let sources: Vec<_> = (0..256).map(|_| source()).collect();
    for image in &sources {
        upload(&mut renderer, image);
    }
    let mut elapsed = Vec::new();
    for _ in 0..4096 {
        renderer.images.begin_frame();
        for source in &sources {
            renderer.images.retain_source(source.data.id());
        }
        let start = Instant::now();
        renderer.images.finish_frame();
        elapsed.push(start.elapsed());
    }
    assert_eq!(renderer.image_cache_stats().0, sources.len());
    elapsed.sort_unstable();
    eprintln!(
        "{} live textures, {} frames, finish p50={:.3?}, p95={:.3?}",
        sources.len(),
        elapsed.len(),
        elapsed[elapsed.len() / 2],
        elapsed[elapsed.len() * 95 / 100]
    );
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn retained_images_survive_without_draws_and_retired_images_are_reclaimed() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let retained = source();
    let retired = source();
    let idle = source();
    let transient = source();
    renderer.images.begin_frame();
    for image in [&retained, &retired, &idle] {
        renderer.images.retain_source(image.data.id());
        upload(&mut renderer, image);
    }
    upload(&mut renderer, &transient);
    drop(transient);
    renderer.images.finish_frame();
    assert_eq!(renderer.image_cache_stats().0, 3);

    drop(retired);
    for frame in 1..=241 {
        renderer.images.begin_frame();
        renderer.images.retain_source(retained.data.id());
        renderer.images.finish_frame();
        assert_eq!(
            renderer.image_cache_stats().0,
            if frame <= 240 { 2 } else { 1 }
        );
    }
    // Only the registered source was kept, even though both still have CPU owners.
    let uploads = renderer.image_cache_stats().2;
    upload(&mut renderer, &retained);
    assert_eq!(renderer.image_cache_stats().2, uploads);
    upload(&mut renderer, &idle);
    assert_eq!(renderer.image_cache_stats().2, uploads + 1);
}
