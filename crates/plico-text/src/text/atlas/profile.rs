use super::*;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    time::Instant,
};

#[test]
#[ignore = "manual benchmark for native glyph atlas misses"]
fn profile_cold_glyph_atlas() {
    let mut atlas = Atlas::new().unwrap();
    let text = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789 àçü 中文🙂";
    let glyphs: Vec<_> = [14., 19.25, 29.5]
        .into_iter()
        .flat_map(|size| atlas.shape(text, size, 400).unwrap())
        .collect();
    let mut digest = DefaultHasher::new();
    for glyph in &glyphs {
        for phase in 0..4 {
            let entry = atlas.get(glyph, phase).unwrap();
            entry.rect.hash(&mut digest);
            entry.origin.hash(&mut digest);
            entry.colored.hash(&mut digest);
        }
    }
    atlas.pixels.hash(&mut digest);
    let misses = atlas.entry_count();
    assert!(misses > 700);
    let mut samples = Vec::new();
    for iteration in 0..54 {
        atlas.clear();
        let start = Instant::now();
        for glyph in &glyphs {
            for phase in 0..4 {
                black_box(atlas.get(black_box(glyph), phase).unwrap());
            }
        }
        let elapsed = start.elapsed();
        assert_eq!(atlas.entry_count(), misses);
        if iteration >= 4 {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    eprintln!(
        "{misses} atlas misses p50 {:?} p95 {:?} digest {:016x}",
        samples[25],
        samples[47],
        digest.finish()
    );
}
