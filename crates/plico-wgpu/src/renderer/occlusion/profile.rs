//! Opt-in release probe. Work alternates between whole-draw culling and
//! partial culling on the same device, assets, scene and target.
use super::*;
use crate::{Draw, Renderer};
use kurbo::{Affine, Rect};
use peniko::{Blob, Color, Gradient, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use plico_renderer::{Scene, style::CornerRadii};
use std::{hint::black_box, sync::Arc, time::Instant};

const SIZE: [u32; 2] = [3840, 2096];
const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BG: [f32; 4] = [16. / 255., 20. / 255., 32. / 255., 1.];
const X: [f64; 3] = [32., 1312., 2592.];

fn chart() -> ImageBrush {
    let mut bytes = Vec::with_capacity(1152 * 1816 * 4);
    for y in 0..1816 {
        for x in 0..1152 {
            let h = 930. + 420. * (x as f64 / 135.).sin() + 215. * (x as f64 / 65.).sin();
            let v = (y as f64 - h).abs();
            bytes.extend_from_slice(if v < 2. {
                &[120, 218, 251, 235]
            } else if y % 100 == 0 || x % 160 == 0 {
                &[180, 193, 215, 95]
            } else if (y as f64) > h {
                &[60, 150, 250, 80]
            } else {
                &[8, 20, 51, 16]
            });
        }
    }
    ImageBrush::new(ImageData {
        data: Blob::new(Arc::new(bytes)),
        width: 1152,
        height: 1816,
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
    })
}

fn cards(mode: &str, chart: &ImageBrush) -> Scene {
    let mut scene = Scene::new();
    let bottom = if mode.ends_with("-half") {
        1104.
    } else {
        2056.
    };
    let page = Rect::new(0., 0., 3840., 2096.);
    scene.fill_shape(Color::from_rgba8(16, 20, 32, 255), &page);
    if mode.starts_with("panel") || mode.starts_with("gradient") {
        let base = Rect::new(8., 8., 3832., 2088.);
        if mode.starts_with("panel") {
            scene.fill_shape(Color::from_rgba8(35, 44, 63, 255), &base);
        } else {
            let ramp = Gradient::new_linear((0., 0.), (0., 2048.)).with_stops([
                Color::from_rgba8(41, 49, 87, 255),
                Color::from_rgba8(17, 31, 42, 255),
            ]);
            scene.fill_shape(&ramp, &base);
        }
    } else if mode.starts_with("image") {
        scene.draw_image(
            chart.into(),
            Affine::translate((8., 8.)) * Affine::scale_non_uniform(3824. / 1152., 2080. / 1816.),
        );
    } else if mode == "hidden" {
        for x in X {
            scene.fill_shape(
                Color::from_rgba8(122, 47, 181, 170),
                &Rect::new(x + 80., 96., x + 1120., bottom - 56.),
            );
        }
    }
    for x in X {
        let rect = Rect::new(x, 40., x + 1216., bottom);
        let corners = CornerRadii::uniform(24.);
        scene.draw_box_fill(
            Affine::IDENTITY,
            rect,
            corners,
            1.,
            Color::from_rgba8(24, 32, 47, 255),
        );
        scene.draw_inside_border(
            Affine::IDENTITY,
            rect,
            corners,
            1.,
            2.,
            Color::from_rgba8(164, 172, 185, 185),
        );
        scene.push_clip(&Rect::new(x + 32., 176., x + 1184., bottom - 64.));
        scene.draw_image(chart.into(), Affine::translate((x + 32., 176.)));
        scene.pop_layer();
    }
    scene
}

// Time the planner separately. A clock read in every tiny pass would bias it.
fn planner(case: &str, items: DrawSource<'_>, background_count: usize) {
    let iterations = (50_000 / items.len()).clamp(50, 4096);
    let mut plan = Plan::default();
    let mut times = [vec![], vec![]];
    for round in 0..35 {
        for mode in [round % 2, 1 - round % 2] {
            let target = (mode == 1).then_some([0, 0, SIZE[0], SIZE[1]]);
            let start = Instant::now();
            for _ in 0..iterations {
                black_box(plan.build(black_box(items), background_count, black_box(target)));
                black_box(&plan);
            }
            if round >= 4 {
                times[mode].push(start.elapsed().as_secs_f64() * 1e6 / iterations as f64);
            }
        }
    }
    for (mode, mut samples) in times.into_iter().enumerate() {
        samples.sort_by(f64::total_cmp);
        println!(
            "planner_us,{case},{mode},{:.4},{:.4}",
            samples[15], samples[29]
        );
    }
}

#[test]
#[ignore = "manual release measurement on a timestamp-capable adapter"]
fn profile_partial_occlusion() {
    let mut renderer = pollster::block_on(Renderer::new_profiled()).unwrap();
    renderer.gpu_timer = super::super::gpu_timer::GpuTimer::new(&renderer.device, true);
    assert!(renderer.supports_gpu_timing());
    renderer.wait_for_class_pipelines();
    println!(
        "adapter={} backend={:?}",
        renderer.adapter_info().name,
        renderer.adapter_info().backend
    );
    let texture = crate::texture::create_2d(
        &renderer.device,
        Some("occlusion sample"),
        crate::texture::extent_2d(SIZE),
        1,
        FMT,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let view = texture.create_view(&Default::default());
    let chart = chart();
    let small = Quad::new([1., 1., 24., 24.], [1.; 4]);
    let cover = Quad::new([256., 256., 512., 512.], [1.; 4]);
    let mut tiles = vec![Draw::Quad(&small); 1000];
    planner("tiles", DrawSource::Borrowed(&tiles), 0);
    tiles.push(Draw::Quad(&cover));
    planner("tiles-panel", DrawSource::Borrowed(&tiles), 0);
    // Stress an unprofitable split: none of these large fills is fully
    // hidden, and each of the eight thin covers would fragment them.
    let fill = Quad::new([0., 0., 1920., 1080.], [0.3; 4]);
    let stripes: [Quad; 8] =
        std::array::from_fn(|i| Quad::new([64., 20. + i as f32 * 120., 1600., 10.], [1.; 4]));
    let mut fragmented = vec![Draw::Quad(&fill); 1000];
    fragmented.extend(stripes.iter().map(Draw::Quad));
    planner("fragmented", DrawSource::Borrowed(&fragmented), 0);

    println!(
        "case,rep,partial,root_ms,gpu_ms,instances,draw_calls,passes,culled,clipped,saved,prepare_us,encode_us,submit_us"
    );
    for case in [
        "flat",
        "hidden",
        "panel-half",
        "gradient-half",
        "image-half",
        "panel",
        "gradient",
        "image",
    ] {
        let scene = cards(case, &chart);
        let prepared = renderer.prepare_scene(&scene, SIZE).unwrap();
        // The first opaque solid is folded into the render-pass clear.
        planner(case, DrawSource::Prepared(&prepared), 1);
        let mut snapshot = |off| {
            renderer.profile_no_partial_occlusion = off;
            renderer.render_scene(&scene, SIZE, BG, false).unwrap()
        };
        assert!(snapshot(true) == snapshot(false), "{case} changed pixels");
        let mut rows = String::new();
        for i in 0..116 {
            for mode in [i % 2, 1 - i % 2] {
                renderer.profile_no_partial_occlusion = mode == 0;
                assert!(
                    renderer
                        .render_scene_to_view(&scene, SIZE, BG, false, &view, FMT)
                        .unwrap()
                );
                renderer
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                let gpu = renderer.take_gpu_stage_sample().unwrap();
                let stats = renderer.batch_stats();
                let cpu = renderer.frame_budget();
                assert_eq!(gpu.root_color.count, 1);
                if i >= 16 {
                    use std::fmt::Write;
                    writeln!(
                        rows,
                        "{case},{},{mode},{:.6},{:.6},{},{},{},{},{},{},{:.4},{:.4},{:.4}",
                        i - 16,
                        gpu.root_color.elapsed_ms,
                        gpu.frame_ms,
                        stats.instances,
                        stats.draw_calls,
                        stats.passes,
                        stats.occlusion_culled_draws,
                        stats.occlusion_clipped_draws,
                        stats.occlusion_clipped_pixels,
                        cpu.prepare_ms * 1e3,
                        cpu.encode_ms * 1e3,
                        cpu.submit_ms * 1e3
                    )
                    .unwrap();
                }
            }
        }
        print!("{rows}");
    }
}
