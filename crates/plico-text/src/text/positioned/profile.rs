use super::*;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    time::Instant,
};

#[test]
#[ignore = "manual CPU benchmark for recoloring positioned Cairo glyphs"]
fn profile_positioned_glyph_recolor() {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}\n%{index}", "Noto Sans CJK SC"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let selection = str::from_utf8(&output.stdout).unwrap();
    let (path, index) = selection.split_once('\n').unwrap();
    let face = Font::from_bytes(std::fs::read(path).unwrap(), index.parse().unwrap()).unwrap();
    let glyphs: Vec<_> = (0x4e00..0x4e60)
        .map(|codepoint| Glyph {
            id: face.native.get_char_index(codepoint).unwrap(),
            x: 0.25,
            y: 0.75,
        })
        .collect();
    let mut samples = Vec::new();
    let mut hash = DefaultHasher::new();
    for sample in 0..220 {
        let color = if sample % 2 == 0 {
            [0.11, 0.52, 0.84, 1.]
        } else {
            [0.87, 0.29, 0.52, 0.63]
        };
        let start = Instant::now();
        for glyph in &glyphs {
            let bitmap = face.raster(&[*glyph], 26., true, color).unwrap().unwrap();
            black_box(&bitmap);
            if sample < 2 {
                bitmap.origin.hash(&mut hash);
                bitmap.size.hash(&mut hash);
                bitmap.rgba.hash(&mut hash);
            }
        }
        if sample >= 20 {
            samples.push(start.elapsed());
        }
    }
    samples.sort_unstable();
    eprintln!(
        "glyphs={} p50 {:?} p95 {:?} digest {:016x}",
        glyphs.len(),
        samples[100],
        samples[190],
        hash.finish()
    );
}

#[test]
fn single_outline_matches_cairo_across_pixel_phases() {
    for (family, chars) in [("sans-serif", "AgQjŽ"), ("Noto Sans CJK SC", "一字廣漢服")] {
        let output = std::process::Command::new("fc-match")
            .args(["-f", "%{file}\n%{index}", family])
            .output()
            .unwrap();
        assert!(output.status.success());
        let selection = str::from_utf8(&output.stdout).unwrap();
        let (path, index) = selection.split_once('\n').unwrap();
        let font = Font::from_bytes(std::fs::read(path).unwrap(), index.parse().unwrap()).unwrap();
        for codepoint in chars.chars() {
            let Some(id) = font.native.get_char_index(codepoint as usize) else {
                continue;
            };
            for size in [12., 19.25, 26., 31.75] {
                for [x, y] in [
                    [0., 0.],
                    [0.25, 0.75],
                    [0.53125, -0.125],
                    [-0.99, 0.02],
                    [0.997, -0.997],
                ] {
                    for color in [[0.11, 0.52, 0.84, 1.], [0.87, 0.29, 0.52, 0.63]] {
                        let render = |use_outline| {
                            font.raster_impl(
                                &[Glyph { id, x, y }],
                                RasterStyle {
                                    size,
                                    hint: true,
                                    color,
                                    matrix: [1., 0., 0., 1., 0., 0.],
                                    embolden: [0.; 2],
                                },
                                |_, _| true,
                                use_outline,
                            )
                            .unwrap()
                            .unwrap()
                        };
                        let expected = render(false);
                        let actual = render(true);
                        assert_eq!(actual.origin, expected.origin);
                        assert_eq!(actual.size, expected.size);
                        assert_eq!(
                            actual.rgba, expected.rgba,
                            "{family} {codepoint} {size}px {x},{y} {color:?}"
                        );
                    }
                }
            }
        }
    }
}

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
