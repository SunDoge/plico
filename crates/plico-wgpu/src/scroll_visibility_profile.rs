//! Measures one retained scroll scene through the production damage encoder.
use super::{Renderer, percentile};
use kurbo::{Affine, BezPath, Rect, Stroke};
use peniko::{BlendMode, Color, Fill, Gradient};
use plico_renderer::{Scene, svg::SvgImage};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    time::Instant,
};

#[cfg(all(target_os = "linux", feature = "window"))]
#[path = "window_scroll_profile.rs"]
mod window;

const SIZE: [u32; 2] = [1280, 800];
const FRAMES: usize = 48;

fn fixtures(step: f64, size: [u32; 2]) -> Vec<Scene> {
    let width = f64::from(size[0]);
    let row_width = width - 176.;
    let mut list = Scene::new();
    for row in 0..56 {
        let y = f64::from(row) * 54.;
        let icon = SvgImage::parse(&format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
                <path d="M0 0h32v32H0z" fill="#2590{row:02x}"/>
                <path d="M2 28C9 19 23 19 29 4" stroke="#ffd450" fill="none"/>
            </svg>"##,
        ))
        .unwrap();
        let clip = Rect::new(0., y, row_width, y + 48.);
        list.push_layer(BlendMode::default(), 0.9, Affine::IDENTITY, &clip, None);
        list.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(232, 239, 247),
            None,
            &clip.to_rounded_rect(8.),
        );
        list.draw_svg(icon.document().clone(), Affine::translate((10., y + 8.)));
        let mut chart = BezPath::new();
        chart.move_to((0., 26.));
        chart.curve_to((24., 4.), (48., f64::from(row) / 3.), (96., 18.));
        chart.line_to((96., 34.));
        chart.line_to((0., 34.));
        chart.close_path();
        let gradient = Gradient::new_linear((0., 0.), (90., 32.)).with_stops([
            Color::from_rgb8(43, 110, 195),
            Color::from_rgb8(114, 102, 207),
        ]);
        list.fill(
            Fill::NonZero,
            Affine::translate((row_width - 230., y + 5.)),
            &gradient,
            None,
            &chart,
        );
        list.stroke(
            &Stroke::new(2.).with_dashes(0.5, [4., 3.]),
            Affine::translate((row_width - 114., y + 5.)),
            Color::from_rgb8(68, 117, 170),
            None,
            &chart,
        );
        list.pop_layer();
    }
    (0..FRAMES)
        .map(|frame| {
            let mut scene = Scene::new();
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(246, 248, 252),
                None,
                &Rect::new(0., 0., width, f64::from(size[1])),
            );
            scene.push_clip_layer(Affine::IDENTITY, &Rect::new(60., 96., width - 90., 696.));
            scene.append_cached_scene(
                list.clone(),
                Affine::translate((72., 96. - frame as f64 * step)),
            );
            scene.pop_layer();
            scene
        })
        .collect()
}

#[test]
#[ignore = "manual GPU scroll benchmark; not a CI speed threshold"]
fn profile_scroll_visibility_end_to_end() {
    profile_scroll(6.25, false);
}

#[test]
#[ignore = "manual GPU scroll benchmark; not a CI speed threshold"]
fn profile_integer_scroll_visibility_end_to_end() {
    profile_scroll(6., false);
}

#[test]
#[ignore = "manual GPU scroll benchmark; not a CI speed threshold"]
fn profile_half_pixel_scroll_visibility_end_to_end() {
    profile_scroll(6.5, false);
}

#[test]
#[ignore = "manual GPU scroll benchmark; not a CI speed threshold"]
fn profile_standalone_scroll_visibility_end_to_end() {
    let size = [2400, 800];
    profile_scenes_at_size(&fixtures(6., size), size, false);
}

#[test]
#[ignore = "manual GPU scroll benchmark; not a CI speed threshold"]
fn profile_standalone_subpixel_scroll_visibility_end_to_end() {
    let size = [2400, 800];
    profile_scenes_at_size(&fixtures(6.25, size), size, false);
}

#[test]
#[ignore = "manual GPU scroll benchmark; not a CI speed threshold"]
fn profile_isolated_scroll_copy() {
    for shift in [false, true, true, false] {
        profile_scroll(6., shift);
    }
}

fn profile_scroll(step: f64, shift: bool) {
    eprintln!("scroll_step={step} scroll_copy={shift}");
    profile_scenes(&fixtures(step, SIZE), shift);
}

pub(super) fn profile_scenes(scenes: &[Scene], shift: bool) {
    profile_scenes_at_size(scenes, SIZE, shift);
}

fn profile_scenes_at_size(scenes: &[Scene], size: [u32; 2], shift: bool) {
    let instance = wgpu::Instance::new(crate::instance_descriptor());
    let mut renderer = pollster::block_on(Renderer::new_compatible(&instance, None, true)).unwrap();
    eprintln!("adapter {:?}", renderer.adapter_info());
    renderer.scroll_reuse.enabled = shift;
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    let mut hash = DefaultHasher::new();
    for scene in scenes {
        let actual = renderer.render_scene(scene, size, [1.; 4], true).unwrap();
        let expected = oracle.render_scene(scene, size, [1.; 4], false).unwrap();
        assert!(
            actual == expected,
            "scroll damage pixels differ from full replay"
        );
        actual.hash(&mut hash);
    }
    eprintln!("frame_hash={:016x}", hash.finish());
    drop(oracle);

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let output = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scroll visibility profile destination"),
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
    let (mut cpu, mut gpu, mut completed) = (Vec::new(), Vec::new(), Vec::new());
    let mut damage = Vec::new();
    let mut copies = 0;
    let mut layer_passes = 0;
    let mut draw_calls = 0;
    let mut peak_layer_bytes = 0;
    renderer.prepare_present(format).unwrap();
    for _ in 0..5 {
        renderer.trim_raster_cache();
        renderer.trim_image_cache();
        renderer.invalidate_scene_damage();
        for scene in scenes {
            let started = Instant::now();
            assert!(
                renderer
                    .render_scene_to_view(scene, size, [1.; 4], true, &destination, format)
                    .unwrap()
            );
            cpu.push(started.elapsed().as_secs_f64() * 1000.);
            renderer
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            peak_layer_bytes = peak_layer_bytes.max(renderer.layer_pool_stats().retained_bytes);
            renderer.poll_gpu_budget();
            gpu.push(renderer.frame_budget().gpu_ms.unwrap());
            let stats = renderer.batch_stats();
            copies += usize::from(stats.scroll_copy_pixels != 0);
            layer_passes += stats.layer_color_passes;
            draw_calls += stats.draw_calls;
            completed.push(started.elapsed().as_secs_f64() * 1000.);
            damage.push(renderer.scene_damage_coverage(size) * 100.);
        }
    }
    assert_eq!(copies, if shift { 5 * (scenes.len() - 1) } else { 0 });
    eprintln!("copies={copies} layer_color_passes={layer_passes} draw_calls={draw_calls}");
    eprintln!("peak_layer_bytes={peak_layer_bytes}");
    eprintln!("damage percent p50={:.3}", percentile(&mut damage, 50));
    for (label, timings) in [
        ("cpu", &mut cpu),
        ("gpu", &mut gpu),
        ("complete", &mut completed),
    ] {
        eprintln!(
            "{label} milliseconds p50={:.3} p95={:.3} n={}",
            percentile(timings, 50),
            percentile(timings, 95),
            timings.len(),
        );
    }
}
