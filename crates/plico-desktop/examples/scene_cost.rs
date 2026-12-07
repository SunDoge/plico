//! CPU scene cost for changing one label color in a retained tree.
//! CPU only; no GPU or present. Complements memo_backend_probe, which
//! reports whole-frame totals.
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::{TreeSource, TreeView, prelude::*};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};
struct Counted;
static ENABLED: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if ENABLED.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            BYTES.fetch_add(l.size(), Relaxed);
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, s: usize) -> *mut u8 {
        if ENABLED.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            BYTES.fetch_add(s, Relaxed);
        }
        unsafe { System.realloc(p, l, s) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if ENABLED.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            BYTES.fetch_add(l.size(), Relaxed);
        }
        unsafe { System.alloc_zeroed(l) }
    }
}
#[global_allocator]
static A: Counted = Counted;
struct Demo {
    count: usize,
    changed: bool,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            for i in 0..self.count {
                text("Retained paragraph")
                    .key(i)
                    .color(if i == 0 && self.changed {
                        Color::Literal(0xff0000)
                    } else {
                        Color::Literal(0x222222)
                    })
                    .show(ui);
            }
        });
    }
}
fn main() {
    println!(
        "labels,scene_p50_us,scene_p95_us,build_p50_us,paint_runs,allocs_per_frame,bytes_per_frame"
    );
    for count in [100, 500, 1_000, 2_000, 4_000] {
        let mut source = TreeSource::with_clock(
            Demo {
                count,
                changed: false,
            },
            plico::VirtualClock::default(),
        );
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let mut scene_us = Vec::with_capacity(100);
        let mut build_us = Vec::with_capacity(100);
        let mut paint_runs = 0;
        let mut allocs = 0;
        let mut bytes = 0;
        for frame in 0..120 {
            ALLOCS.store(0, Relaxed);
            BYTES.store(0, Relaxed);
            ENABLED.store(true, Relaxed);
            source.update(|view| view.changed = !view.changed);
            let result = source.render_frame(&mut scene, &mut text, (800, 600), 1.);
            ENABLED.store(false, Relaxed);
            let (_, build_ms, scene_ms) = result.unwrap();
            if frame >= 20 {
                assert_eq!(source.tree.last_created_nodes(), 0);
                assert_eq!(source.tree.last_layout_runs(), 0);
                scene_us.push(scene_ms * 1e3);
                build_us.push(build_ms * 1e3);
                paint_runs += source.tree.last_paint_runs();
                allocs += ALLOCS.load(Relaxed);
                bytes += BYTES.load(Relaxed);
            }
        }
        scene_us.sort_by(f64::total_cmp);
        build_us.sort_by(f64::total_cmp);
        let frames = scene_us.len() as f64;
        println!(
            "{count},{:.3},{:.3},{:.3},{:.2},{:.2},{:.2}",
            scene_us[49],
            scene_us[94],
            build_us[49],
            paint_runs as f64 / frames,
            allocs as f64 / frames,
            bytes as f64 / frames,
        );
    }
}
