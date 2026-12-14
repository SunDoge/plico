//! Allocation comparison for prepared command traversal, not a GUI/frame benchmark.
use plico_renderer::Scene;
use std::{hint::black_box, time::Instant};

#[path = "../../../tests/support/counted_allocator.rs"]
mod counted_allocator;
use counted_allocator::{Counted, measure_thread};

#[global_allocator]
static ALLOCATOR: Counted<false, true> = Counted;

fn main() -> plico_wgpu::Result<()> {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new())?;
    let mut scene = Scene::new();
    for i in 0..10_000 {
        let x = f64::from(i % 100);
        let y = f64::from(i / 100);
        scene.fill(
            peniko::Fill::NonZero,
            kurbo::Affine::IDENTITY,
            peniko::Color::WHITE,
            None,
            &kurbo::Rect::new(x, y, x + 1., y + 1.),
        );
    }
    let prepared = renderer.prepare_scene(&scene, [128, 128])?;
    for borrowed in [false, true] {
        let ((count, elapsed), allocations, bytes) = measure_thread(|| {
            let start = Instant::now();
            let mut count = 0;
            for _ in 0..100 {
                if borrowed {
                    for draw in prepared.draw_iter() {
                        black_box(draw);
                        count += 1;
                    }
                } else {
                    for draw in prepared.draws() {
                        black_box(draw);
                        count += 1;
                    }
                }
            }
            (count, start.elapsed())
        });
        assert_eq!(count, prepared.draw_iter().len() * 100);
        if borrowed {
            assert_eq!(allocations, 0);
        }
        println!(
            "prepared-traversal: borrowed={borrowed} draws={count} allocations={allocations} requested_bytes={bytes} elapsed_us={}",
            elapsed.as_micros()
        );
    }
    let (elapsed, allocations, bytes) = measure_thread(|| -> plico_wgpu::Result<_> {
        let start = Instant::now();
        for _ in 0..100 {
            black_box(renderer.prepare_scene(&scene, [128, 128])?);
        }
        Ok(start.elapsed())
    });
    assert_eq!(allocations, 0, "warm prepared-scene hits allocated");
    println!(
        "prepared-cache-hit: calls=100 allocations={allocations} requested_bytes={bytes} elapsed_us={}",
        elapsed?.as_micros()
    );
    Ok(())
}
