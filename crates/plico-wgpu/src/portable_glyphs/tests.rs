use super::GlyphCache;
use kurbo::{Affine, Rect, Vec2};
use plico_renderer::{PaintCommand, TextContext, text::layout_text};

#[test]
#[ignore = "requires system fonts"]
fn portable_ink_encloses_outline_and_bitmap_rasters_at_fractional_phases() {
    let mut text = TextContext::new();
    let mut cache = GlyphCache::default();
    let viewport = Rect::new(-128., -128., 1200., 1200.);
    let mut observed_runs = 0;
    let mut observed_color = false;
    for size in [13., 22.5, 55.] {
        let layout = layout_text(
            &mut text,
            "A\u{301}\u{308}\u{302} café 漢字 🙂 עברית العربية",
            size,
        );
        let scene = text.glyph_scene(&layout);
        for command in scene.commands.iter() {
            if !matches!(command, PaintCommand::GlyphRun { .. }) {
                continue;
            }
            for skew in [None, Some(Affine::skew(0.25, 0.))] {
                let mut base = command.clone();
                let PaintCommand::GlyphRun {
                    glyph_transform, ..
                } = &mut base
                else {
                    unreachable!();
                };
                *glyph_transform = skew;
                let measured = cache.measure_ink(&base).unwrap();
                assert_eq!(cache.measure_ink(&base), Some(measured));
                for x in [-8.9, -8.025, 0., 9.75] {
                    for y in [-6.01, -6., -0.5, 0.125, 0.95, 19.7] {
                        let mut shifted = base.clone();
                        let PaintCommand::GlyphRun { transform, .. } = &mut shifted else {
                            unreachable!();
                        };
                        *transform = Affine::translate((x, y));
                        if let Some((Some(image), raster)) =
                            cache.raster(&shifted, viewport).unwrap()
                        {
                            if image
                                .data
                                .as_ref()
                                .as_chunks::<4>()
                                .0
                                .iter()
                                .all(|pixel| pixel[3] == 0)
                            {
                                continue;
                            }
                            assert!(
                                !measured.is_zero_area(),
                                "size={size}, translation=({x}, {y}), raster={raster:?}"
                            );
                            let expected = measured + Vec2::new(x, y);
                            assert_eq!(
                                raster.intersect(expected),
                                raster,
                                "size={size}, translation=({x}, {y}), ink={expected:?}, raster={raster:?}"
                            );
                            observed_runs += 1;
                            observed_color |= image
                                .data
                                .as_ref()
                                .as_chunks::<4>()
                                .0
                                .iter()
                                .any(|pixel| pixel[0] != pixel[1]);
                        }
                    }
                }
            }
        }
    }
    assert!(observed_runs >= 24);
    assert!(
        observed_color,
        "fixture must exercise a non-grayscale color glyph"
    );
    assert!(cache.stats().2 > 0);
}

#[test]
#[ignore = "manual CPU benchmark requiring system fonts"]
fn profile_portable_glyph_windows() {
    use plico_renderer::{PaintContext, text::layout_text_styled_with_spacing};
    use std::{hint::black_box, sync::Arc, time::Instant};

    let mut text = TextContext::new();
    let mut cache = GlyphCache::default();
    text.set_positioned_ink_measurer(move |command| cache.measure_ink(command));
    let layout = layout_text_styled_with_spacing(
        &mut text,
        "Plico café 漢字 🙂 ".repeat(25_000).into(),
        13.,
        400.,
        false,
        0.,
        None,
        plico_renderer::style::TextAlign::Start,
        [200, 40, 30, 255],
        Arc::from([]),
        None,
        Some(408.),
    );
    let mut draw = |windowed, y| {
        let mut paint = PaintContext::new_clipped(440., 240., 0., 1., &mut text);
        if windowed {
            paint.draw_text_layout_in_viewport(&layout, [16., y]);
        } else {
            paint.draw_text_layout(&layout, [16., y]);
        }
        paint.finish().flattened()
    };
    let mut counts = [0; 2];
    for (mode, label) in [(0, "full"), (1, "windowed")] {
        let start = Instant::now();
        counts[mode] = draw(mode == 1, 0.).commands.len();
        eprintln!(
            "Swash {label}: {} commands, first encoding and expansion {:.3?}",
            counts[mode],
            start.elapsed()
        );
    }
    let mut samples = [Vec::new(), Vec::new()];
    for step in 0..120 {
        let offset = -11.5 * f64::from(step);
        for trial in 0..2 {
            let mode = (step % 2) as usize ^ trial;
            let start = Instant::now();
            black_box(draw(mode == 1, offset));
            samples[mode].push(start.elapsed());
        }
    }
    for timings in &mut samples {
        timings.sort_unstable();
    }
    assert!(counts[0] > 100 * counts[1]);
    eprintln!(
        "Swash full frame p50 {:.3?}; windowed frame p50 {:.3?}",
        samples[0][60], samples[1][60]
    );
}
