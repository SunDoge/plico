use crate::Result;
use kurbo::Rect;
use peniko::ImageData;
use plico_renderer::{PaintCommand, TextContext, text::layout_text};
use std::{hint::black_box, time::Instant};

#[cfg(all(target_os = "linux", feature = "system-text"))]
#[test]
fn cairo_positioned_glyph_working_set_keeps_hundreds_of_rasters() {
    use crate::glyphs::GlyphCache;
    assert_reuses_working_set(GlyphCache::default(), GlyphCache::raster);
}

#[test]
fn swash_positioned_glyph_working_set_keeps_hundreds_of_rasters() {
    #[cfg(not(target_os = "linux"))]
    use crate::glyphs::GlyphCache;
    #[cfg(target_os = "linux")]
    use crate::portable_glyphs::GlyphCache;
    assert_reuses_working_set(GlyphCache::default(), GlyphCache::raster);
}

fn assert_reuses_working_set<C>(
    mut cache: C,
    raster: impl Fn(&mut C, &PaintCommand, Rect) -> Result<Option<(Option<ImageData>, Rect)>>,
) {
    let mut text = TextContext::new();
    let layout = layout_text(&mut text, "M", 18.);
    let scene = text.glyph_scene(&layout);
    let command = scene
        .commands
        .iter()
        .find(|command| matches!(command, PaintCommand::GlyphRun { .. }))
        .unwrap();
    let commands: Vec<_> = (0..512)
        .map(|value| {
            let mut command = command.clone();
            let PaintCommand::GlyphRun { brush, .. } = &mut command else {
                unreachable!();
            };
            *brush = peniko::Brush::Solid(peniko::Color::from_rgba8(
                (value % 256) as u8,
                (value / 256) as u8,
                200,
                255,
            ));
            command
        })
        .collect();
    let clip = Rect::new(-10., -10., 100., 100.);
    let mut read = || {
        commands
            .iter()
            .map(|command| {
                raster(&mut cache, command, clip)
                    .unwrap()
                    .unwrap()
                    .0
                    .unwrap()
                    .data
                    .id()
            })
            .collect::<Vec<_>>()
    };
    let first = read();
    assert_eq!(first, read());
}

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

#[cfg(all(target_os = "linux", feature = "system-text"))]
#[test]
#[ignore = "manual CPU benchmark for a warm terminal-sized grid"]
fn profile_cairo_terminal_glyph_cache_hits() {
    let mut cache = crate::glyphs::GlyphCache::default();
    let mut text = TextContext::new();
    let layout = layout_text(&mut text, "Plico", 18.);
    let scene = text.glyph_scene(&layout);
    let command = scene
        .commands
        .iter()
        .find(|command| matches!(command, PaintCommand::GlyphRun { .. }))
        .unwrap();
    let PaintCommand::GlyphRun { glyphs, .. } = command else {
        unreachable!()
    };
    let commands: Vec<_> = (0..48)
        .flat_map(|row| (0..64).map(move |column| (row, column)))
        .map(|(row, column)| {
            let mut command = command.clone();
            let PaintCommand::GlyphRun {
                glyphs: instance,
                transform,
                ..
            } = &mut command
            else {
                unreachable!()
            };
            let cell = glyphs[(row + column) % glyphs.len()];
            *instance = vec![plico_renderer::Glyph { x: 0., ..cell }].into();
            *transform =
                kurbo::Affine::translate((column as f64 * 9., row as f64 * 22.)) * *transform;
            command
        })
        .collect();
    let clip = Rect::new(-50., -50., 650., 1150.);
    let mut samples = Vec::with_capacity(160);
    let mut initial = None;
    let mut pixels = 0;
    for frame in 0..180 {
        let start = Instant::now();
        for command in &commands {
            let (image, bounds) = cache.raster(black_box(command), clip).unwrap().unwrap();
            let image = image.unwrap();
            pixels = black_box(pixels + u64::from(image.width) * u64::from(image.height));
            black_box(bounds);
        }
        let elapsed = start.elapsed();
        let stats = cache.stats();
        assert_eq!(stats, *initial.get_or_insert(stats));
        if frame >= 20 {
            samples.push(elapsed);
        }
    }
    assert!(pixels > 0);
    samples.sort_unstable();
    eprintln!(
        "{} terminal glyphs: p50 {:?}, p95 {:?}",
        commands.len(),
        samples[80],
        samples[152]
    );
}
