//! Native X11 upload probe. Compare sparse edits with and without damage tracking.
#[cfg(all(target_os = "linux", feature = "surface"))]
use plico_wgpu::SurfaceHost;
#[cfg(all(target_os = "linux", feature = "surface"))]
#[path = "surface-lifecycle/x11.rs"]
#[allow(dead_code)]
mod x11;

#[cfg(all(target_os = "linux", feature = "surface"))]
fn main() {
    use kurbo::Rect;
    use peniko::Color;
    use plico_renderer::Scene;
    use plico_wgpu::WgpuWindow;
    use std::time::{Duration, Instant};
    let window = x11::Drawable::open(1280, 800);
    window.show();
    let mut gpu = WgpuWindow::from_host(window, false).unwrap();
    gpu.resize(1280, 800);
    println!(
        "{:?} {}",
        gpu.adapter_info().backend,
        gpu.adapter_info().name
    );
    for damage in [false, true] {
        gpu.set_damage_tracking(damage);
        for dense in [false, true] {
            let mut samples = Vec::new();
            for i in 0..140 {
                let mut scene = Scene::new();
                for j in 0..4000 {
                    let x = f64::from(j % 80) * 16.;
                    let y = f64::from(j / 80) * 16.;
                    let v = if (dense || j == 2000) && i % 2 == 0 {
                        220
                    } else {
                        60
                    };
                    scene.fill_shape(
                        Color::from_rgb8(v, 100, 180),
                        &Rect::new(x, y, x + 12., y + 12.),
                    );
                }
                let start = Instant::now();
                while !gpu.present(&scene, Color::BLACK).unwrap() {
                    assert!(start.elapsed() < Duration::from_secs(5));
                    std::thread::sleep(Duration::from_micros(100));
                }
                if i >= 20 {
                    let frame = gpu.frame_budget();
                    assert!(!gpu.last_present_skipped());
                    samples.push([
                        frame.instances as f64,
                        frame.upload_bytes as f64,
                        frame.upload_ms * 1000.,
                        frame.prepare_ms * 1000.,
                        start.elapsed().as_secs_f64() * 1e6,
                    ]);
                }
            }
            let median: [f64; 5] = std::array::from_fn(|i| {
                samples.sort_by(|a, b| a[i].total_cmp(&b[i]));
                samples[samples.len() / 2][i]
            });
            println!(
                "damage={damage} dense={dense} instances,bytes,upload_us,prepare_us,present_us={median:.2?}"
            );
        }
    }
}
#[cfg(not(all(target_os = "linux", feature = "surface")))]
fn main() {
    eprintln!("Run on Linux with --features vulkan-presentation");
}
