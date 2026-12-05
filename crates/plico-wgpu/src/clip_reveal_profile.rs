use super::{Renderer, percentile};
use kurbo::{Affine, Rect};
use peniko::{Color, Fill};
use plico_renderer::Scene;
use std::time::Instant;

#[test]
#[ignore = "manual GPU clip-reveal comparison; not a CI speed threshold"]
fn profile_clip_reveal_strip() {
    profile_reveal(
        |step| [Rect::new(32., 60., 1232., 560.25 + f64::from(step) * 4.)],
        None,
    );
}

#[test]
#[ignore = "manual GPU bitmap clip-reveal comparison; not a CI speed threshold"]
fn profile_bitmap_clip_reveal() {
    use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
    use std::sync::Arc;
    let pixels: Vec<_> = (0..56 * 22)
        .flat_map(|i| [94, i as u8, (i / 56) as u8 * 9, 217])
        .collect();
    let brush = ImageBrush::new(ImageData {
        data: Blob::new(Arc::new(pixels)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: 56,
        height: 22,
    });
    profile_reveal(
        |step| [Rect::new(32., 60., 1232., 560.25 + f64::from(step) * 4.)],
        Some(&brush),
    );
}

#[test]
#[ignore = "manual GPU clip-reveal comparison; not a CI speed threshold"]
fn profile_clip_reveal_corner() {
    profile_reveal(
        |step| {
            let step = f64::from(step);
            [Rect::new(32., 60., 1168.25 + step * 2., 560.25 + step * 4.)]
        },
        None,
    );
}

#[test]
#[ignore = "manual GPU clip-move comparison; not a CI speed threshold"]
fn profile_disjoint_clip_move() {
    profile_reveal(
        |step| {
            if step.is_multiple_of(2) {
                [Rect::new(38.25, 66.25, 258.75, 262.75)]
            } else {
                [Rect::new(982.25, 542.25, 1202.75, 738.75)]
            }
        },
        None,
    );
}

#[test]
#[ignore = "manual GPU clip comparison; not a CI speed threshold"]
fn profile_two_clip_edits() {
    profile_reveal(
        |step| {
            let step = f64::from(step);
            [
                Rect::new(32., 60., 592.25, 560.25 + step * 4.),
                Rect::new(632., 64., 1170.25 + step * 2., 688.75),
            ]
        },
        None,
    );
}

fn profile_reveal<const N: usize>(
    clips: impl Fn(u32) -> [Rect; N],
    bitmap: Option<&peniko::ImageBrush>,
) {
    let instance = wgpu::Instance::new(crate::instance_descriptor());
    let mut renderer = pollster::block_on(Renderer::new_compatible(&instance, None, true)).unwrap();
    eprintln!("adapter={:?}", renderer.adapter_info());
    let size = [1280, 800];
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let output = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("clip reveal profile destination"),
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
    let destination = output.create_view(&Default::default());
    let scenes: Vec<_> = (0_u32..64)
        .map(|frame| {
            let mut scene = Scene::new();
            let step = 32 - frame.abs_diff(32);
            for clip in clips(step) {
                scene.push_clip_layer(Affine::IDENTITY, &clip);
                for row in 0..30 {
                    for col in 0..20 {
                        let x = 32. + f64::from(col) * 60.;
                        let y = 60. + f64::from(row) * 25.;
                        let transform = Affine::translate((x, y));
                        let shape = Rect::new(0., 0., 56., 22.).to_rounded_rect(5.);
                        let brush = bitmap.map_or_else(
                            || peniko::BrushRef::from(Color::from_rgb8(90 + row, 160, 210 - col)),
                            peniko::BrushRef::from,
                        );
                        scene.fill(Fill::NonZero, transform, brush, None, &shape);
                    }
                }
                scene.pop_layer();
            }
            scene
        })
        .collect();
    for strip in [false, true, true, false] {
        renderer.scene_damage.set_clip_strip_damage(strip);
        let (mut cpu, mut gpu, mut coverage) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..3 {
            renderer.invalidate_scene_damage();
            for (frame, scene) in scenes.iter().enumerate() {
                let started = Instant::now();
                assert!(
                    renderer
                        .render_scene_to_view(scene, size, [1.; 4], true, &destination, format)
                        .unwrap()
                );
                let cpu_ms = started.elapsed().as_secs_f64() * 1000.;
                renderer
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                renderer.poll_gpu_budget();
                if frame > 0 {
                    cpu.push(cpu_ms);
                    gpu.push(renderer.frame_budget().gpu_ms.unwrap());
                    coverage.push(renderer.scene_damage_coverage(size));
                }
            }
        }
        eprintln!(
            "strip={strip} cpu_p50={:.3}ms gpu_p50={:.3}ms gpu_p95={:.3}ms coverage_p50={:.3}%",
            percentile(&mut cpu, 50),
            percentile(&mut gpu, 50),
            percentile(&mut gpu, 95),
            percentile(&mut coverage, 50) * 100.,
        );
    }
}
