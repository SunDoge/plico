use super::*;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    time::Instant,
};

#[test]
#[ignore = "manual CPU benchmark for positioned Cairo extents and rasterization"]
fn profile_positioned_scaled_font() {
    let path = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "sans-serif"])
        .output()
        .unwrap();
    assert!(path.status.success());
    let font = Font::from_bytes(
        std::fs::read(str::from_utf8(&path.stdout).unwrap()).unwrap(),
        0,
    )
    .unwrap();
    let glyphs: Vec<_> = "Plico Cairo positioned text sample"
        .chars()
        .enumerate()
        .map(|(index, ch)| Glyph {
            id: font.native.get_char_index(ch as usize).unwrap(),
            x: index as f64 * 9. + 0.25,
            y: 24.75,
        })
        .collect();
    let raster = |style, render| {
        font.raster_if(black_box(&glyphs), style, |origin, size| {
            black_box((origin, size));
            render
        })
        .unwrap()
    };
    let style = |sample: usize| RasterStyle {
        size: [16., 19.25, 22., 23.5][sample % 4],
        hint: sample.is_multiple_of(2),
        color: [0.8, 0.3, 0.2, 0.75],
        matrix: if sample.is_multiple_of(3) {
            [1., 0., 0.2, 1., 0.25, 0.]
        } else {
            [1., 0., 0., 1., 0., 0.]
        },
        embolden: if sample.is_multiple_of(7) {
            [0.25, 0.5]
        } else {
            [0.; 2]
        },
    };
    let mut digest = DefaultHasher::new();
    for sample in 0..84 {
        let bitmap = raster(style(sample), true).unwrap();
        bitmap.origin.hash(&mut digest);
        bitmap.size.hash(&mut digest);
        bitmap.rgba.hash(&mut digest);
    }
    for render in [false, true] {
        let mut samples = Vec::new();
        for iteration in 0..540 {
            let start = Instant::now();
            for sample in 0..24 {
                black_box(raster(style(sample), render));
            }
            let elapsed = start.elapsed();
            if iteration >= 40 {
                samples.push(elapsed);
            }
        }
        samples.sort_unstable();
        eprintln!(
            "render={render} p50 {:?} p95 {:?} digest {:016x}",
            samples[250],
            samples[475],
            digest.finish()
        );
    }
}
