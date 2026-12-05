use super::{Panes, wheel};
use plico::VirtualClock;
use plico_desktop::Source;
use plico_renderer::{FrameSource, Point, Scene, TextContext, WheelDeltaMode};
use plico_wgpu::Renderer;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    time::{Duration, Instant},
};

const SIZE: [u32; 2] = [1280, 800];

#[test]
#[ignore = "manual native GPU submission benchmark; not a CI speed threshold"]
fn profile_split_scroll_scene_end_to_end() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Panes {
            alternate: false,
            widths: [540., 650.],
            height: 700.,
            rows: [120, 880],
        },
        clock.clone(),
    )
    .with_background(peniko::Color::WHITE);
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (SIZE[0], SIZE[1]), 1.)
        .unwrap();

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let destination = wgpu::TextureDescriptor {
        label: Some("split scroll benchmark destination"),
        size: wgpu::Extent3d {
            width: SIZE[0],
            height: SIZE[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        texture_binding_view_dimension: None,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    };
    let output = gpu
        .device
        .create_texture(&destination)
        .create_view(&Default::default());
    eprintln!("split adapter {:?}", renderer.adapter_info());

    let mut hash = DefaultHasher::new();
    let mut reference = Scene::new();
    let mut app = Vec::new();
    let mut submit = Vec::new();
    let mut complete = Vec::new();
    let mut damage = Vec::new();
    for frame in 0..(5 * 48) {
        clock.advance(Duration::from_millis(16)).unwrap();
        let start = Instant::now();
        let delta = if frame % 48 < 24 { 6.25 } else { -6.25 };
        assert!(
            source
                .handle_event(wheel::scroll(
                    Point { x: 70., y: 60. },
                    [0., delta],
                    WheelDeltaMode::Pixel
                ))
                .handled
        );
        source
            .render_frame(&mut scene, &mut text, (SIZE[0], SIZE[1]), 1.)
            .unwrap();
        let app_ms = start.elapsed().as_secs_f64() * 1000.;
        assert!(
            renderer
                .render_scene_to_view(&scene, SIZE, [1.; 4], true, &output, format)
                .unwrap()
        );
        let submission_ms = start.elapsed().as_secs_f64() * 1000.;
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let complete_ms = start.elapsed().as_secs_f64() * 1000.;
        if frame < 48 {
            plico_renderer::scene::build_presented_scene_scaled_layers(
                &mut reference,
                &[source.placed_nodes()],
                &mut text,
                SIZE[0],
                SIZE[1],
                peniko::Color::WHITE,
                1.,
            );
            let actual = renderer.render_scene(&scene, SIZE, [1.; 4], true).unwrap();
            let expected = oracle
                .render_scene(&reference, SIZE, [1.; 4], false)
                .unwrap();
            assert!(actual == expected, "split frame {frame}");
            actual.hash(&mut hash);
        } else {
            app.push(app_ms);
            submit.push(submission_ms);
            complete.push(complete_ms);
            damage.push(renderer.scene_damage_coverage(SIZE) * 100.);
        }
    }
    eprintln!("split frame_hash={:016x}", hash.finish());
    for (name, values) in [
        ("app_ms", &mut app),
        ("submit_ms", &mut submit),
        ("complete_ms", &mut complete),
        ("damage_percent", &mut damage),
    ] {
        values.sort_by(f64::total_cmp);
        eprintln!(
            "split {name} p50={:.3} p95={:.3} n={}",
            values[values.len() / 2],
            values[(values.len() * 95).div_ceil(100) - 1],
            values.len()
        );
    }
}
