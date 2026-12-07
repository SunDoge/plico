//! Release benchmark matching `crates/plico/examples/memo_probe.rs` workload.
//! Run: cargo run --release -p plico-tree --example bench_tree

use plico_tree::{Tree, prelude::*};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counted;
static ENABLED: AtomicBool = AtomicBool::new(false);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ENABLED.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if ENABLED.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(size, Relaxed);
        }
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if ENABLED.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
        }
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counted = Counted;

const WARMUP: usize = 16;
const SAMPLES: usize = 120;

fn p50(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn bench_rows(rows: usize) {
    let labels: Vec<String> = (0..rows)
        .map(|i| format!("Node {i:05} · Tokyo · available"))
        .collect();

    for (case, sparse) in [("stable_borrowed", false), ("sparse_borrowed", true)] {
        let mut tree = Tree::new();
        let show = |ui: &mut Ui<'_>, changed: bool| {
            for (i, label) in labels.iter().enumerate() {
                row().key(i).gap(8.).padding(4.).show(ui, |ui| {
                    text(label.as_str()).show(ui);
                    text(if changed && i == 0 { "Busy" } else { "Idle" }).show(ui);
                });
            }
        };
        for i in 0..WARMUP {
            tree.declare(|ui| show(ui, sparse && i % 2 == 1));
        }
        let mut times = Vec::with_capacity(SAMPLES);
        let mut calls = 0;
        let mut bytes = 0;
        let mut visited = 0;
        for i in 0..SAMPLES {
            CALLS.store(0, Relaxed);
            BYTES.store(0, Relaxed);
            let start = Instant::now();
            ENABLED.store(true, Relaxed);
            let stats = tree.declare(|ui| show(ui, sparse && i % 2 == 1));
            ENABLED.store(false, Relaxed);
            times.push(start.elapsed().as_secs_f64() * 1e6);
            calls = CALLS.load(Relaxed);
            bytes = BYTES.load(Relaxed);
            visited = stats.visited;
        }
        println!(
            "plico-tree,{case},{rows},{:.3},{calls},{bytes},{visited}",
            p50(times)
        );
    }

    // True O(1) retained_memo
    {
        let mut tree = Tree::new();
        let show = |ui: &mut Ui<'_>, changed: bool| {
            ui.memo((), |ui| {
                for (i, label) in labels.iter().enumerate() {
                    row().key(i).gap(8.).padding(4.).show(ui, |ui| {
                        text(label.as_str()).show(ui);
                        text("Idle").show(ui);
                    });
                }
            });
            text(if changed { "Busy" } else { "Idle" }).show(ui);
        };
        for i in 0..WARMUP {
            tree.declare(|ui| show(ui, i % 2 == 1));
        }
        let mut times = Vec::with_capacity(SAMPLES);
        let mut calls = 0;
        let mut bytes = 0;
        let mut visited = 0;
        for i in 0..SAMPLES {
            CALLS.store(0, Relaxed);
            BYTES.store(0, Relaxed);
            let start = Instant::now();
            ENABLED.store(true, Relaxed);
            let stats = tree.declare(|ui| show(ui, i % 2 == 1));
            ENABLED.store(false, Relaxed);
            times.push(start.elapsed().as_secs_f64() * 1e6);
            calls = CALLS.load(Relaxed);
            bytes = BYTES.load(Relaxed);
            visited = stats.visited;
        }
        println!(
            "plico-tree,retained_memo,{rows},{:.3},{calls},{bytes},{visited}",
            p50(times)
        );
    }
}

fn main() {
    println!("engine,case,rows,p50_us,alloc_calls,alloc_bytes,visited");
    for rows in [100, 1_000, 10_000] {
        bench_rows(rows);
    }
}
