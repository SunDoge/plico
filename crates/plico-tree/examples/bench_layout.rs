//! Exercise the shared layout graph without declaration, painting or text shaping.
//! cargo run --release -p plico-tree --example bench_layout
use std::{hint::black_box, time::Instant};

use plico_renderer::TextContext;
use plico_tree::{Size, Tree, prelude::*};

#[component]
fn fixture(ui: &mut Ui<'_>, count: usize) {
    column().size_full().show(ui, |ui| {
        for i in 0..count {
            row()
                .key(i)
                .width_full()
                .height(30.)
                .shrink(0.)
                .gap(8.)
                .show(ui, |ui| {
                    box_().size(20., 20.).show(ui);
                    box_().height(20.).grow(1.).show(ui);
                    box_().absolute(4., 4.).size(8., 8.).show(ui);
                });
        }
    });
}

fn main() {
    for count in [100, 1000, 3000] {
        let mut tree = Tree::new();
        let mut text = TextContext::new();
        let stats = tree.declare(|ui| fixture(ui, count));
        assert_eq!(stats.duplicate_keys, 0);
        let mut samples = Vec::new();
        for i in 0..136 {
            let start = Instant::now();
            tree.layout(&mut text, Size::new(960. + (i % 16) as f32, 720.));
            let us = start.elapsed().as_secs_f64() * 1e6;
            assert!(black_box(tree.last_layout_runs()) > 0);
            if i >= 16 {
                samples.push(us);
            }
        }
        samples.sort_unstable_by(f64::total_cmp);
        println!(
            "{count} rows, p50 {:.1} us, p95 {:.1} us",
            samples[59], samples[113]
        );
    }
}
