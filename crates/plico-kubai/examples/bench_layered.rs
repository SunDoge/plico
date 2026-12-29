//! Pair the same animated SVG with stock resvg and Plico's SVG renderer.
//! Measures changed frames only. No GPU, texture upload, or display wait.
use std::{hint::black_box, time::Instant};

use plico_kubai::{icon as kubai, layered};
use plico_renderer::SvgDocument;
use plico_tree::testing::prelude::*;
use resvg::tiny_skia::{Pixmap, Transform};

fn document(scene: &Scene) -> SvgDocument {
    scene
        .collect_commands(|c| match c {
            PaintCommand::Svg { document, .. } => Some(document.clone()),
            _ => None,
        })
        .pop()
        .expect("missing Kubai artwork")
}

fn raster(doc: &SvgDocument, side: u32, optimized: bool) -> Duration {
    let start = Instant::now();
    let mut pixels = Pixmap::new(side, side).unwrap();
    let scale = side as f32 / doc.0.size().width();
    let transform = Transform::from_scale(scale, scale);
    if optimized {
        doc.render(transform, &mut pixels.as_mut());
    } else {
        resvg::render(&doc.0, transform, &mut pixels.as_mut());
    }
    black_box(pixels);
    start.elapsed()
}

fn sample(icon: &'static layered::Icon, side: u32, samples: &mut Vec<[Duration; 5]>) {
    let mut t = TreeTester::render_with((24., 24.), icon, |icon, ui| {
        kubai(*icon).color(Color::Literal(0x3f70f7)).show(ui);
    });
    let mut prior = document(&t.scene);
    raster(&prior, side, false);
    raster(&prior, side, true);
    t.move_pointer(12., 12.);
    for frame in 1..=(icon.span() * 0.12).ceil() as u32 {
        let start = Instant::now();
        t.advance(Duration::from_secs_f64(1. / 120.));
        let update = start.elapsed();
        assert_eq!(t.source.tree.last_layout_runs(), 0);
        let doc = document(&t.scene);
        if doc != prior {
            let fast_first = frame.is_multiple_of(2);
            let a = raster(&doc, side, fast_first);
            let b = raster(&doc, side, !fast_first);
            let (stock, fast) = if fast_first { (b, a) } else { (a, b) };
            samples.push([update, stock, fast, update + stock, update + fast]);
            prior = doc;
        }
    }
    assert!(!t.frame_pending());
}

fn main() {
    println!("px,frames,stage,median_us,p95_us");
    for side in [24, 48, 96] {
        let mut samples = Vec::new();
        for icon in [
            layered::folder(),
            layered::lock(),
            layered::key(),
            layered::copy(),
            layered::settings(),
            layered::bell(),
            layered::mail(),
            layered::trash(),
        ] {
            sample(icon, side, &mut samples);
        }
        for (i, stage) in ["update", "resvg", "plico", "total_resvg", "total_plico"]
            .iter()
            .enumerate()
        {
            samples.sort_unstable_by_key(|s| s[i]);
            let n = samples.len();
            let us = |p: usize| samples[(n - 1) * p / 100][i].as_secs_f64() * 1e6;
            println!("{side},{n},{stage},{:.1},{:.1}", us(50), us(95));
        }
    }
}
