//! Run with `cargo run --release -p plico-tree --example bench_local_state`.
use std::{hint::black_box, time::Instant};

use plico_renderer::TextContext;
use plico_tree::{Size, Tree, prelude::*};

const ROWS: usize = 1_000;
const SAMPLES: usize = 120;

fn label(ui: &mut Ui<'_>) {
    ui.local(
        || 0u32,
        |count, ui| {
            black_box(count);
            text("Local state").show(ui);
        },
    );
}

fn main() {
    for keyed_rows in [false, true] {
        let declare = |ui: &mut Ui<'_>| {
            column().width_full().show(ui, |ui| {
                for index in 0..ROWS {
                    if keyed_rows {
                        row().key(index).show(ui, label);
                    } else {
                        label(ui);
                    }
                }
            });
        };
        let mut tree = Tree::new();
        let mut text = TextContext::new();
        let mounted = tree.declare(declare).created;
        let mut declaration = [0; SAMPLES];
        let mut layout = [0; SAMPLES];
        for index in 0..(16 + SAMPLES) {
            let start = Instant::now();
            black_box(tree.declare(declare));
            let declaration_ns = start.elapsed().as_nanos();
            let start = Instant::now();
            tree.layout(&mut text, Size::new(800. + (index % 2) as f32, 32_000.));
            let layout_ns = start.elapsed().as_nanos();
            if let Some(sample) = index.checked_sub(16) {
                declaration[sample] = declaration_ns;
                layout[sample] = layout_ns;
            }
        }
        declaration.sort_unstable();
        layout.sort_unstable();
        let mode = if keyed_rows { "keyed rows" } else { "siblings" };
        println!(
            "{mode}: mounted={mounted} declare_us={:.2} resize_layout_us={:.2}",
            declaration[SAMPLES / 2] as f64 / 1_000.,
            layout[SAMPLES / 2] as f64 / 1_000.
        );
    }
}
