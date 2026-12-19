use super::*;

fn system_face(family: &str) -> Font {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}\n%{index}", family])
        .output()
        .unwrap();
    assert!(output.status.success());
    let selection = str::from_utf8(&output.stdout).unwrap();
    let (path, index) = selection.split_once('\n').unwrap();
    Font::from_bytes(std::fs::read(path).unwrap(), index.parse().unwrap()).unwrap()
}

#[test]
fn single_outline_matches_cairo_across_pixel_phases() {
    for (family, chars) in [("sans-serif", "AgQjŽ"), ("Noto Sans CJK SC", "一字廣漢服")] {
        let font = system_face(family);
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
fn cold_and_repeated_outline_runs_match_cairo() {
    for (family, chars) in [("sans-serif", "AgQjŽ"), ("Noto Sans CJK SC", "一字廣漢服")] {
        let font = system_face(family);
        let ids: Vec<_> = chars
            .chars()
            .filter_map(|c| font.native.get_char_index(c as usize))
            .collect();
        if ids.len() < 2 {
            continue;
        }
        for size in [12., 19.25, 26., 31.75] {
            for step in [size + 1., size - 0.25, 1.5, -size] {
                for phase in [0., 0.25, 0.5, 0.75, 0.99, -0.125] {
                    let glyphs: Vec<_> = ids
                        .iter()
                        .enumerate()
                        .map(|(i, &id)| Glyph {
                            id,
                            x: i as f64 * step + phase,
                            y: -phase,
                        })
                        .collect();
                    let render = |use_outline| {
                        font.raster_impl(
                            &glyphs,
                            RasterStyle {
                                size,
                                hint: true,
                                color: [0.87, 0.29, 0.52, 0.63],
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
                    *font.masks.get_or_init(RefCell::default).borrow_mut() =
                        outline::Masks::default();
                    for _ in 0..2 {
                        let actual = render(true);
                        assert_eq!(actual.origin, expected.origin);
                        assert_eq!(actual.size, expected.size);
                        assert!(
                            actual.rgba == expected.rgba,
                            "{family} {size}px step={step} phase={phase}"
                        );
                    }
                }
            }
        }
    }
}
