use super::{reference, textures::Plane};
use kurbo::{Affine, Rect, RoundedRect};
use peniko::{Color, Fill};
use plico_renderer::{ExternalSurface, Scene};
use plico_wgpu::{ChromaSiting, ExternalNv12Texture, ExternalTexture, Renderer, YuvMatrix};
use std::sync::Arc;
use wgpu::TextureFormat;

const SIZE: [u32; 2] = [5, 3];
const Y: [u8; 15] = [
    16, 235, 117, 130, 160, 0, 255, 81, 145, 164, 50, 78, 88, 236, 180,
];
const UV: [u8; 12] = [128, 128, 144, 44, 66, 181, 149, 122, 175, 234, 120, 93];

fn compare(actual: &[u8], expected: &[u8]) {
    assert_eq!(actual.len(), expected.len());
    for (index, (&actual, &expected)) in actual.iter().zip(expected).enumerate() {
        let tolerance = if index % 4 == 3 { 0 } else { 2 };
        assert!(
            actual.abs_diff(expected) <= tolerance,
            "byte {index}: {actual} vs {expected}"
        );
    }
}

fn nv12(
    luma: &Plane,
    chroma: &Plane,
    matrix: YuvMatrix,
    full: bool,
    siting: ChromaSiting,
) -> Arc<ExternalNv12Texture> {
    Arc::new(
        ExternalNv12Texture::new(
            luma.texture.clone(),
            chroma.texture.clone(),
            matrix,
            full,
            siting,
        )
        .unwrap(),
    )
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn scene_nv12_matches_cpu_reference_on_odd_dimensions() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let luma = Plane::new(&gpu.device, SIZE, TextureFormat::R8Unorm, 1);
    let chroma = Plane::new(
        &gpu.device,
        SIZE.map(|n| n.div_ceil(2)),
        TextureFormat::Rg8Unorm,
        2,
    );
    luma.upload(&gpu.queue, &Y);
    chroma.upload(&gpu.queue, &UV);
    for (index, matrix) in [YuvMatrix::Bt601, YuvMatrix::Bt709, YuvMatrix::Bt2020]
        .into_iter()
        .enumerate()
    {
        for full in [false, true] {
            for siting in [
                ChromaSiting::Centered,
                ChromaSiting::Left,
                ChromaSiting::TopLeft,
            ] {
                let surface = nv12(&luma, &chroma, matrix, full, siting);
                let mut scene = Scene::new();
                scene.draw_external_surface(
                    ExternalSurface::new(1, 1, SIZE, "wgpu", surface),
                    Affine::IDENTITY,
                    1.,
                );
                let actual = renderer.render_scene(&scene, SIZE, [0.; 4], false).unwrap();
                compare(
                    &actual,
                    &reference::rgba(SIZE, &Y, &UV, index as u32, full, siting),
                );
            }
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn scene_nv12_composites_and_repaints_revised_frames() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let luma = Plane::new(&gpu.device, SIZE, TextureFormat::R8Unorm, 1);
    let chroma = Plane::new(&gpu.device, [3, 2], TextureFormat::Rg8Unorm, 2);
    chroma.upload(&gpu.queue, &UV);
    let siting = ChromaSiting::Left;
    let video = nv12(&luma, &chroma, YuvMatrix::Bt709, false, siting);
    let rgba = Plane::new(&gpu.device, SIZE, TextureFormat::Rgba8Unorm, 4);
    let packed = Arc::new(ExternalTexture::new(rgba.texture.clone(), SIZE));
    let compose = |surface| {
        let mut scene = Scene::new();
        let clip = RoundedRect::from_rect(Rect::new(1., 1., 7., 6.), 1.8);
        scene.push_layer(
            peniko::BlendMode::default(),
            0.75,
            Affine::IDENTITY,
            &clip,
            None,
        );
        // Plain geometry adjacent to the video must keep its own shader.
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::WHITE,
            None,
            &Rect::new(1., 1., 3., 6.),
        );
        scene.draw_external_surface(surface, Affine::translate((2., 2.)), 0.65);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::WHITE,
            None,
            &Rect::new(6., 1., 7., 6.),
        );
        scene.pop_layer();
        scene
    };
    let mut frames = Vec::new();
    let background = [0.1, 0.2, 0.3, 1.];
    for (revision, y) in [Y, Y.map(|luma| 255 - luma)].into_iter().enumerate() {
        luma.upload(&gpu.queue, &y);
        let scene = compose(ExternalSurface::new(
            1,
            revision as u64,
            SIZE,
            "wgpu",
            video.clone(),
        ));
        frames.push(
            renderer
                .render_scene(&scene, [9, 7], background, true)
                .unwrap(),
        );
    }
    assert_ne!(frames[0], frames[1]);
    for (revision, (y, actual)) in [Y, Y.map(|luma| 255 - luma)]
        .into_iter()
        .zip(frames)
        .enumerate()
    {
        rgba.upload(
            &gpu.queue,
            &reference::rgba(SIZE, &y, &UV, 1, false, siting),
        );
        let reference = compose(ExternalSurface::new(
            2,
            revision as u64,
            SIZE,
            "wgpu",
            packed.clone(),
        ));
        let expected = renderer
            .render_scene(&reference, [9, 7], background, false)
            .unwrap();
        compare(&actual, &expected);
    }
}
