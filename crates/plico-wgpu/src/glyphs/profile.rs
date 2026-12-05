use crate::Result;
use kurbo::Rect;
use peniko::ImageData;
use plico_renderer::{PaintCommand, TextContext, text::layout_text};
use std::{hint::black_box, time::Instant};

#[cfg(all(target_os = "linux", feature = "system-text"))]
#[test]
#[ignore = "manual CPU benchmark for warm positioned glyph raster lookups"]
fn profile_cairo_positioned_glyph_cache_hits() {
    use crate::glyphs::GlyphCache;
    profile(GlyphCache::default(), GlyphCache::raster, GlyphCache::stats);
}

#[test]
#[ignore = "manual CPU benchmark for warm positioned glyph raster lookups"]
fn profile_swash_positioned_glyph_cache_hits() {
    #[cfg(not(target_os = "linux"))]
    use crate::glyphs::GlyphCache;
    #[cfg(target_os = "linux")]
    use crate::portable_glyphs::GlyphCache;
    profile(GlyphCache::default(), GlyphCache::raster, GlyphCache::stats);
}

fn profile<C>(
    mut cache: C,
    raster: impl Fn(&mut C, &PaintCommand, Rect) -> Result<Option<(Option<ImageData>, Rect)>>,
    stats: impl Fn(&C) -> (usize, usize, usize, usize),
) {
    let mut text = TextContext::new();
    let lines: String = (0..128)
        .map(|line| format!("{line:03} Plico – rendered baseline with a repeated label\n"))
        .collect();
    let layout = layout_text(&mut text, &lines, 18.);
    let scene = text.glyph_scene(&layout);
    let runs: Vec<_> = scene
        .commands
        .iter()
        .filter(|command| matches!(command, PaintCommand::GlyphRun { .. }))
        .collect();
    assert!((128..=256).contains(&runs.len()));
    let clip = Rect::new(-200., -200., 1600., 4000.);
    for command in &runs {
        assert!(
            raster(&mut cache, command, clip)
                .unwrap()
                .unwrap()
                .0
                .is_some()
        );
    }
    let initial = stats(&cache);
    let mut samples = Vec::new();
    for iteration in 0..520 {
        let start = Instant::now();
        for command in &runs {
            black_box(raster(&mut cache, black_box(command), clip).unwrap());
        }
        let elapsed = start.elapsed();
        if iteration >= 20 {
            samples.push(elapsed);
        }
    }
    assert_eq!(stats(&cache), initial);
    samples.sort_unstable();
    eprintln!(
        "{} warm glyph runs p50 {:?} p95 {:?}",
        runs.len(),
        samples[250],
        samples[475]
    );
}
