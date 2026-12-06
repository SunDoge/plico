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
            &ImageSampling {
                quality: ImageQuality::Low,
                extend: [Extend::Pad; 2],
                mipmaps: false,
                sample_mips: false,
            }
            .binding_key(image),
        )
        .unwrap();
}

#[test]
#[ignore = "manual CPU image-cache hit benchmark; requires a wgpu adapter"]
fn profile_image_cache_hits() {
    use std::time::Instant;

    const FRAMES: usize = 4096;
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let sources: Vec<_> = (0..256).map(|_| source()).collect();
    for image in &sources {
        upload(&mut renderer, image);
    }
    let (_, _, initial_uploads, _) = renderer.image_cache_stats();
    let mut elapsed = Vec::with_capacity(FRAMES);
    for frame in 0..FRAMES {
        renderer.images.begin_frame();
        let start = Instant::now();
        // Vary the access order while visiting every entry once per frame.
        for index in 0..sources.len() {
            let index = (index * 97 + frame) % sources.len();
            upload(&mut renderer, &sources[index]);
        }
        elapsed.push(start.elapsed());
        renderer.images.finish_frame();
    }
    let (entries, _, uploads, hits) = renderer.image_cache_stats();
    assert_eq!(entries, sources.len());
    assert_eq!(uploads, initial_uploads);
    assert_eq!(hits, (FRAMES * sources.len()) as u64);
    elapsed.sort_unstable();
    eprintln!(
        "{entries} live textures, {FRAMES} frames, lookup p50={:.3?}, p95={:.3?}",
        elapsed[FRAMES / 2],
        elapsed[FRAMES * 95 / 100]
    );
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

#[test]
#[ignore = "requires a working wgpu adapter"]
fn retained_source_stamps_do_not_hide_a_reusable_allocation() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let retained = source();
    let released = source();
    renderer.images.begin_frame();
    upload(&mut renderer, &retained);
    upload(&mut renderer, &released);
    renderer.images.finish_frame();

    renderer.images.begin_frame();
    renderer.images.retain_source(retained.data.id());
    renderer.images.finish_frame();
    drop(released);
    // The oldest entry was stamped by retention without being promoted.
    // A more recent texture has been released and is still a valid donor.
    let bindings = renderer.image_binding_stats().1;
    upload(&mut renderer, &source());
    assert_eq!(renderer.image_binding_stats().1, bindings);
    assert_eq!(renderer.image_cache_stats().0, 2);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn one_large_upload_can_evict_multiple_older_textures() {
    const MIB: usize = 1024 * 1024;
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let pixels = Arc::new(vec![255; 24 * MIB]);
    let prior: Vec<_> = (0..4)
        .map(|_| ImageData {
            data: peniko::Blob::new(pixels.clone()),
            width: 4096,
            height: 1536,
            ..source()
        })
        .collect();
    renderer.images.begin_frame();
    for image in &prior {
        upload(&mut renderer, image);
    }
    let incoming = ImageData {
        data: peniko::Blob::new(Arc::new(vec![255; 64 * MIB])),
        width: 4096,
        height: 4096,
        ..source()
    };
    upload(&mut renderer, &incoming);
    let (count, bytes, uploads, _) = renderer.image_cache_stats();
    assert_eq!((count, bytes, uploads), (3, 112 * MIB, 5));
    for image in &prior[2..] {
        upload(&mut renderer, image);
    }
    assert_eq!(renderer.image_cache_stats().2, uploads);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn pressure_reuses_compatible_textures_with_live_cpu_snapshots() {
    use kurbo::Affine;
    use plico_renderer::Scene;

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let with_pixels = |pixels| ImageData {
        data: peniko::Blob::new(Arc::new(pixels)),
        ..source()
    };
    let images: Vec<_> = (0..=256)
        .map(|index| with_pixels(vec![index as u8, (index >> 8) as u8, 123, 255]))
        .collect();
    let render = |renderer: &mut Renderer, image: &ImageData| {
        let mut scene = Scene::new();
        scene.draw_image(image.into(), Affine::IDENTITY);
        renderer
            .render_scene(&scene, [1, 1], [0.; 4], false)
            .unwrap()
    };
    let mut warmup = Scene::new();
    for (index, image) in images[..256].iter().enumerate() {
        warmup.draw_image(
            image.into(),
            Affine::translate(((index % 16) as f64, (index / 16) as f64)),
        );
    }
    let pixels = renderer
        .render_scene(&warmup, [16, 16], [0.; 4], false)
        .unwrap();
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(&images[..256])
            .all(|(pixel, image)| pixel == image.data.data())
    );
    let bindings = renderer.image_binding_stats().1;
    assert_eq!(renderer.image_cache_stats().0, 256);
    assert_eq!(render(&mut renderer, &images[256]), images[256].data.data());
    assert_eq!(renderer.image_binding_stats().1, bindings);
    assert_eq!(renderer.image_cache_stats().0, 256);
    assert_eq!(renderer.image_cache_stats().2, 257);

    // Replaying the evicted source must reupload the original CPU snapshot.
    assert_eq!(render(&mut renderer, &images[0]), images[0].data.data());
    assert_eq!(renderer.image_cache_stats().2, 258);

    // The next eviction candidate is still referenced by this draw stream.
    let new = with_pixels(vec![0, 64, 255, 255]);
    let mut scene = Scene::new();
    scene.draw_image((&new).into(), Affine::IDENTITY);
    scene.draw_image((&images[2]).into(), Affine::translate((1., 0.)));
    let pixels = renderer
        .render_scene(&scene, [2, 1], [0.; 4], false)
        .unwrap();
    assert_eq!(&pixels[..4], new.data.data());
    assert_eq!(&pixels[4..], images[2].data.data());
}
