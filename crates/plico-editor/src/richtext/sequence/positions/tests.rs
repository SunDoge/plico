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
fn sparse_utf16_queries_match_a_scan_in_a_large_mixed_paragraph() {
    let value = "Plico café עברית العربية 漢字 🙂 e\u{301}𐐷 ".repeat(4_000);
    let text = Text::new(value.as_str());
    for i in 0..128 {
        let offset = (i * 2713 + text.len() / 2) % text.len();
        assert_eq!(
            text.utf16_boundary(offset),
            scan(value.chars(), 0, 0, offset, true)
        );
        assert_eq!(
            text.utf16_offset(offset),
            scan(value.chars(), 0, 0, offset, false).1
        );
    }
}
