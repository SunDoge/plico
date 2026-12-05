use std::time::Instant;

use plico_renderer::Scene;
use plico_wgpu::Renderer;

pub(crate) fn profile_submission(retained: &[Scene], size: [u32; 2]) {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let flattened: Vec<_> = retained.iter().map(Scene::flattened).collect();
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let gpu = renderer.external_gpu_context();
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("retained fragment profile destination"),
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
    let output = target.create_view(&Default::default());
    eprintln!("adapter={:?}", renderer.adapter_info());
    for (share, scenes) in [
        (false, flattened.as_slice()),
        (true, retained),
        (true, retained),
        (false, flattened.as_slice()),
    ] {
        let (mut cpu, mut coverage) = (Vec::new(), Vec::new());
        for _ in 0..3 {
            renderer.invalidate_scene_damage();
            for (index, scene) in scenes.iter().enumerate() {
                let started = Instant::now();
                assert!(
                    renderer
                        .render_scene_to_view(scene, size, [1.; 4], true, &output, format)
                        .unwrap()
                );
                let elapsed = started.elapsed().as_secs_f64() * 1000.;
                gpu.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                if index > 0 {
                    cpu.push(elapsed);
                    coverage.push(renderer.scene_damage_coverage(size));
                }
            }
        }
        cpu.sort_by(f64::total_cmp);
        coverage.sort_by(f64::total_cmp);
        eprintln!(
            "share={share} n={} cpu p50={:.3}ms, p95={:.3}ms, coverage p50={:.3}%",
            cpu.len(),
            cpu[cpu.len() / 2],
            cpu[cpu.len() * 95 / 100],
            coverage[coverage.len() / 2] * 100.,
        );
    }
}
