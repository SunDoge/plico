//! Offscreen comparison of directly sampled YUV planes with an RGBA upload.
#![cfg(not(target_arch = "wasm32"))]

#[path = "video_planes/reference.rs"]
mod reference;

#[path = "video_planes/textures.rs"]
mod textures;

#[path = "video_planes/scene.rs"]
mod scene;

use kurbo::Affine;
use plico_renderer::{ExternalSurface, Scene};
use plico_wgpu::{ChromaSiting, ExternalNv12Texture, ExternalTexture, YuvMatrix};
use std::sync::Arc;
use std::time::{Duration, Instant};
use textures::{Plane, texture};
use wgpu::{TextureFormat, TextureUsages};

#[test]
#[ignore = "Release benchmark, requires a working wgpu adapter"]
fn profile_nv12_plane_upload_and_draw() {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let (device, queue) = (&gpu.device, &gpu.queue);
    let size = [3840, 2160];
    let pixel_count = (size[0] * size[1]) as usize;
    let luma: Vec<u8> = (0..pixel_count).map(|i| 32 + (i % 180) as u8).collect();
    let chroma = [106, 153, 131, 147].repeat(pixel_count / 8);
    let rgba = reference::rgba(size, &luma, &chroma, 1, false, Default::default());
    let target = texture(
        device,
        size,
        TextureFormat::Rgba8Unorm,
        TextureUsages::RENDER_ATTACHMENT,
    );
    let view = target.create_view(&Default::default());
    let y = Plane::new(device, size, TextureFormat::R8Unorm, 1);
    let uv = Plane::new(
        device,
        size.map(|n| n.div_ceil(2)),
        TextureFormat::Rg8Unorm,
        2,
    );
    let packed = Plane::new(device, size, TextureFormat::Rgba8Unorm, 4);
    let surface = Arc::new(
        ExternalNv12Texture::new(
            y.texture.clone(),
            uv.texture.clone(),
            YuvMatrix::Bt709,
            false,
            ChromaSiting::Centered,
        )
        .unwrap(),
    );
    let packed_surface = Arc::new(ExternalTexture::new(packed.texture.clone(), size));
    eprintln!(
        "{}: RGBA {} bytes/frame, NV12 {} bytes/frame",
        gpu.adapter.name,
        rgba.len(),
        luma.len() + chroma.len()
    );
    for is_nv12 in [false, true, true, false, false, true, true, false] {
        let mut submit = Vec::with_capacity(120);
        let mut complete = Vec::with_capacity(120);
        for index in 0..144 {
            let start = Instant::now();
            let resource = if is_nv12 {
                y.upload(queue, &luma);
                uv.upload(queue, &chroma);
                ExternalSurface::new(1, index, size, "wgpu", surface.clone())
            } else {
                packed.upload(queue, &rgba);
                ExternalSurface::new(2, index, size, "wgpu", packed_surface.clone())
            };
            let mut scene = Scene::new();
            scene.draw_external_surface(resource, Affine::IDENTITY, 1.);
            assert!(
                renderer
                    .render_scene_to_view(
                        &scene,
                        size,
                        [0.; 4],
                        false,
                        &view,
                        TextureFormat::Rgba8Unorm,
                    )
                    .unwrap()
            );
            let submitted = start.elapsed();
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_secs(10)),
                })
                .unwrap();
            let completed = start.elapsed();
            if index >= 24 {
                submit.push(submitted);
                complete.push(completed);
            }
        }
        submit.sort_unstable();
        complete.sort_unstable();
        let label = if is_nv12 { "NV12" } else { "RGBA" };
        eprintln!(
            "{label} submit p50 {:?} p95 {:?}, completion p50 {:?} p95 {:?}",
            submit[60], submit[114], complete[60], complete[114]
        );
    }
}
