use super::*;
use crate::richtext::{Attributes, Run, Text};

#[test]
fn checkpoints_preserve_surrogate_flooring_across_runs_and_edits() {
    let runs = (0..95).map(|i| {
        Run::new(
            match i % 3 {
                0 => "é🙂e\u{301}日本語",
                1 => "אב𐐷العربية",
                _ => "🙂",
            },
            Attributes {
                underline: i % 2 == 0,
                ..Default::default()
            },
        )
    });
    let long = Paragraph {
        runs: runs.collect(),
        ..Default::default()
    };
    let mixed = Text::from_paragraphs([Paragraph::default(), long]);
    let edited = mixed.replace_string(73..75, "𐐷\n🌈", Attributes::default());
    for text in [
        Text::new("日本語 العربية\ń".repeat(44)),
        Text::new("hello 𐐷\n🙂"),
        mixed,
        edited,
    ] {
        let value = text.to_string();
        let mut units = 0;
        let mut ends = vec![0];
        for ch in value.chars() {
            units += ch.len_utf16();
            ends.push(units);
        }
        for (rune, &unit) in ends.iter().enumerate() {
            assert_eq!(text.utf16_offset(rune), unit);
        }
        for unit in 0..=units {
            let rune = ends.partition_point(|&boundary| boundary <= unit) - 1;
            assert_eq!(text.utf16_boundary(unit), (rune, ends[rune]));
        }
        assert_eq!(text.utf16_offset(usize::MAX), units);
        assert_eq!(text.utf16_boundary(usize::MAX), (text.len(), units));
    }
}

#[test]
#[ignore = "manual CPU benchmark for UTF-16 lookups in large rich-text paragraphs"]
fn profile_richtext_utf16_boundaries() {
    use std::{hint::black_box, time::Instant};

    let value = "Plico café עברית العربية 漢字 🙂 e\u{301}𐐷 ".repeat(4_000);
    let text = Text::new(value.as_str());
    let queries: Vec<_> = (0..128)
        .map(|i| (i * 2713 + text.len() / 2) % text.len())
        .collect();
    let mut times = [Vec::with_capacity(65), Vec::with_capacity(65)];
    for step in 0..80 {
        let mut sums = [0; 2];
        for path in [step % 2, 1 - step % 2] {
            let start = Instant::now();
            for &offset in &queries {
                let offset = black_box(offset);
                let (rune, units, forward) = if path == 0 {
                    let (rune, units) = scan(value.chars(), 0, 0, offset, true);
                    (rune, units, scan(value.chars(), 0, 0, offset, false).1)
                } else {
                    let (rune, units) = text.utf16_boundary(offset);
                    (rune, units, text.utf16_offset(offset))
                };
                sums[path] += black_box(rune + units + forward);
            }
            let elapsed = start.elapsed();
            if step >= 15 {
                times[path].push(elapsed);
            }
        }
        assert_eq!(sums[0], sums[1]);
    }
    eprintln!(
        "{} bytes, {} scalar positions, {} query pairs",
        value.len(),
        text.len(),
        queries.len()
    );
    for (label, samples) in ["linear", "indexed"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[32], samples[61]);
    }
}
