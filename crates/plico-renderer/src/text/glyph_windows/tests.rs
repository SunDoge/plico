use super::*;
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

fn windows(bounds: impl IntoIterator<Item = Option<Rect>>) -> GlyphWindows {
    GlyphWindows::from_windows(
        bounds
            .into_iter()
            .map(|ink| Window {
                scene: Scene::new(),
                ink,
            })
            .collect(),
    )
}

#[test]
fn bands_preserve_linear_visibility_and_paint_order() {
    for unknown_ink in [false, true] {
        let windows = windows((0..1031).map(|index| {
            let y = f64::from(index) * 20.;
            match index {
                42 => Some(Rect::ZERO),
                711 if unknown_ink => None,
                805 => Some(Rect::new(-10., 1020., 11., y + 120.)),
                912 => Some(Rect::new(300., y, 401., y + 15.)),
                _ => Some(Rect::new(0., y, 100., y + 30.)),
            }
        }));
        assert!(!windows.bands.is_empty());
        let visible = |window: &&Window, viewport| {
            window
                .ink
                .is_none_or(|ink| !ink.is_zero_area() && !ink.intersect(viewport).is_zero_area())
        };
        for y in (-5..1040).map(|row| f64::from(row) * 20. + 0.5) {
            let viewport = Rect::new(0., y, 240., y + 85.);
            let mut actual = windows
                .candidates(viewport)
                .iter()
                .filter(|w| visible(w, viewport));
            for window in windows.windows.iter().filter(|w| visible(w, viewport)) {
                assert!(
                    actual
                        .next()
                        .is_some_and(|value| std::ptr::eq(window, value)),
                    "{y}"
                );
            }
            assert!(actual.next().is_none(), "{y}");
        }
    }
}

#[test]
#[ignore = "release microbenchmark"]
fn profile_glyph_window_query() {
    const QUERIES: usize = 512;
    let windows = windows((0..8192).map(|row| {
        let y = f64::from(row) * 112.;
        Some(Rect::new(-3., y, 850., y + 116.))
    }));
    let mut destination = Scene::new();
    let mut samples = [Duration::ZERO; 23];
    for sample in &mut samples {
        let start = Instant::now();
        for i in 0..QUERIES {
            let y = (i * 13 % 7000) as f64 * 112. + 0.5;
            windows.append(
                &mut destination,
                black_box(Affine::translate((0., -y))),
                Rect::new(0., 0., 400., 240.),
            );
            black_box(&destination);
        }
        *sample = start.elapsed();
    }
    samples.sort_unstable();
    println!("{QUERIES} queries, p50 {:?}", samples[11]);
}
