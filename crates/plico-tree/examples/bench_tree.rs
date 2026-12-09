//! Release declaration and memo benchmark for the retained Tree.
use plico_tree::{Tree, prelude::*};
use std::{hint::black_box, time::Instant};

#[path = "../../../tests/support/counted_allocator.rs"]
mod counted_allocator;

#[global_allocator]
static ALLOCATOR: counted_allocator::Counted<true> = counted_allocator::Counted;

const WARMUP: usize = 16;
const SAMPLES: usize = 120;
#[derive(Clone, Copy)]
enum Labels {
    Borrowed,
    Format,
    Buffered,
    Scoped,
    Memo,
}
struct Fixture {
    labels: Vec<String>,
}
impl Fixture {
    fn new(rows: usize) -> Self {
        Self {
            labels: (0..rows)
                .map(|i| format!("Node {i:05} · Tokyo · available"))
                .collect(),
        }
    }
    fn show(&self, ui: &mut Ui<'_>, labels: Labels, changed: bool) {
        if matches!(labels, Labels::Memo) {
            ui.memo((), |ui| {
                row().show(ui, |ui| self.show(ui, Labels::Borrowed, false));
            });
            text(if changed { "Busy" } else { "Idle" }).show(ui);
            return;
        }
        for (i, label) in self.labels.iter().enumerate() {
            row().key(i).gap(8.).padding(4.).show(ui, |ui| {
                match labels {
                    Labels::Borrowed => {
                        text(label.as_str()).show(ui);
                    }
                    Labels::Format => {
                        text(format!("Node {i:05} · Tokyo · available")).show(ui);
                    }
                    Labels::Buffered => {
                        fmt!("Node {i:05} · Tokyo · available").show(ui);
                    }
                    Labels::Scoped => {
                        Self::show_scoped(ui, label, changed && i == 0);
                        return;
                    }
                    Labels::Memo => unreachable!(),
                }
                text(if changed && i == 0 { "Busy" } else { "Idle" }).show(ui);
            });
        }
    }

    #[component]
    fn show_scoped(ui: &mut Ui<'_>, label: &str, changed: bool) {
        text(label).key("label").show(ui);
        text(if changed { "Busy" } else { "Idle" })
            .key("label")
            .show(ui);
    }
}
struct Sample {
    total: f64,
    declaration: f64,
    calls: usize,
    bytes: usize,
    visited: usize,
}
fn sample(tree: &mut Tree, fixture: &Fixture, labels: Labels, changed: bool) -> Sample {
    let mut declaration = 0.;
    let start = Instant::now();
    let (stats, calls, bytes) = counted_allocator::measure(|| {
        tree.declare(|ui| {
            let start = Instant::now();
            fixture.show(ui, labels, changed);
            declaration = start.elapsed().as_secs_f64() * 1e6;
        })
    });
    let total = start.elapsed().as_secs_f64() * 1e6;
    assert_eq!(
        (stats.created, stats.removed, stats.duplicate_keys),
        (0, 0, 0)
    );
    if matches!(labels, Labels::Format) {
        assert!(calls >= fixture.labels.len());
    } else {
        assert_eq!((calls, bytes), (0, 0));
    }
    Sample {
        total,
        declaration,
        calls,
        bytes,
        visited: stats.visited,
    }
}
fn percentile(values: &mut [f64], p: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values[((values.len() - 1) as f64 * p).round() as usize]
}
fn report(name: &str, rows: usize, samples: &[Sample]) {
    let n = samples.len() as f64;
    let mut totals: Vec<_> = samples.iter().map(|s| s.total).collect();
    let mut declarations: Vec<_> = samples.iter().map(|s| s.declaration).collect();
    let mut commits: Vec<_> = samples.iter().map(|s| s.total - s.declaration).collect();
    println!(
        "{name},{rows},{:.3},{:.3},{:.3},{:.3},{:.1},{:.1},{:.1}",
        percentile(&mut totals, 0.5),
        percentile(&mut totals, 0.95),
        percentile(&mut declarations, 0.5),
        percentile(&mut commits, 0.5),
        samples.iter().map(|s| s.calls).sum::<usize>() as f64 / n,
        samples.iter().map(|s| s.bytes).sum::<usize>() as f64 / n,
        samples.iter().map(|s| s.visited).sum::<usize>() as f64 / n
    );
}
fn warm(tree: &mut Tree, fixture: &Fixture, labels: Labels) {
    for _ in 0..WARMUP {
        black_box(tree.declare(|ui| fixture.show(ui, labels, false)));
    }
}
fn main() {
    println!(
        "case,rows,total_p50_us,total_p95_us,declaration_p50_us,commit_p50_us,alloc_calls,alloc_bytes,visited"
    );
    for rows in [100, 1_000, 10_000] {
        let fixture = Fixture::new(rows);
        for (name, labels, sparse) in [
            ("stable_borrowed", Labels::Borrowed, false),
            ("sparse_borrowed", Labels::Borrowed, true),
            ("stable_format", Labels::Format, false),
            ("stable_text_macro", Labels::Buffered, false),
            ("scoped_siblings", Labels::Scoped, true),
            ("retained_memo", Labels::Memo, true),
        ] {
            let mut tree = Tree::new();
            warm(&mut tree, &fixture, labels);
            let samples: Vec<_> = (0..SAMPLES)
                .map(|i| sample(&mut tree, &fixture, labels, sparse && i % 2 == 0))
                .collect();
            let visited = if matches!(labels, Labels::Memo) {
                2
            } else {
                rows * 3
            };
            assert!(samples.iter().all(|s| s.visited == visited));
            report(name, rows, &samples);
        }
    }
    // Architectural lower bound only: 100 separate retained trees; leave 99
    // untouched. No shared layout, events, theme propagation or scene composition.
    let fixture = Fixture::new(100);
    let mut islands: Vec<_> = (0..100)
        .map(|_| {
            let mut e = Tree::new();
            warm(&mut e, &fixture, Labels::Borrowed);
            e
        })
        .collect();
    let samples: Vec<_> = (0..SAMPLES)
        .map(|i| sample(&mut islands[0], &fixture, Labels::Borrowed, i % 2 == 0))
        .collect();
    report("isolated_1_of_100_NOT_memo", 10_000, &samples);
    black_box(islands);
}
