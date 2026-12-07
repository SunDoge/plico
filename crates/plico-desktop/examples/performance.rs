//! Reproducible CPU/allocation probe. Run with --release; no window or GPU.
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::prelude::*;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    time::Instant,
};
struct CountingAllocator;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ACTIVE.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if ACTIVE.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            BYTES.fetch_add(size, Relaxed);
        }
        unsafe { System.realloc(ptr, layout, size) }
    }
}
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
#[derive(Default)]
struct Demo {
    extra: bool,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            for index in 0..1000 {
                text("Static row").key(index).show(ui);
            }
            column().show(ui, |ui| {
                if self.extra {
                    text("Added row").show(ui);
                }
            });
        });
    }
}

fn main() {
    let mut source = TreeSource::with_clock(Demo::default(), plico::VirtualClock::default());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (800, 600), 1.)
        .unwrap();
    for structural in [false, true] {
        let mut samples = Vec::with_capacity(200);
        let mut allocations = 0;
        let mut bytes = 0;
        let mut layout_runs = 0;
        let mut paint_runs = 0;
        let mut build_us = 0.;
        let mut scene_us = 0.;
        for frame in 0..220 {
            source.update(|view| view.extra = structural && frame % 2 == 0);
            ALLOCS.store(0, Relaxed);
            BYTES.store(0, Relaxed);
            ACTIVE.store(true, Relaxed);
            let start = Instant::now();
            let result = source.render_frame(&mut scene, &mut text, (800, 600), 1.);
            let elapsed = start.elapsed().as_nanos();
            ACTIVE.store(false, Relaxed);
            let (_, build_ms, scene_ms) = result.unwrap();
            if frame >= 20 {
                samples.push(elapsed);
                allocations += ALLOCS.load(Relaxed);
                bytes += BYTES.load(Relaxed);
                assert_eq!(
                    source.tree.last_created_nodes(),
                    usize::from(structural && frame % 2 == 0)
                );
                if !structural {
                    assert_eq!(source.tree.last_layout_runs(), 0);
                    assert_eq!(source.tree.last_paint_runs(), 0);
                }
                layout_runs += source.tree.last_layout_runs();
                paint_runs += source.tree.last_paint_runs();
                build_us += build_ms * 1000.;
                scene_us += scene_ms * 1000.;
            }
        }
        samples.sort_unstable();
        println!(
            "{}: p50={}us p95={}us p99={}us allocs/frame={} allocated-bytes/frame={} layout-runs/frame={:.1} paint-runs/frame={:.1}",
            if structural {
                "insert/remove"
            } else {
                "unchanged declaration"
            },
            samples[100] / 1000,
            samples[190] / 1000,
            samples[198] / 1000,
            allocations / 200,
            bytes / 200,
            layout_runs as f64 / 200.,
            paint_runs as f64 / 200.
        );
        println!(
            "  mean phases: build={:.1}us scene={:.1}us",
            build_us / 200.,
            scene_us / 200.
        );
    }
}
