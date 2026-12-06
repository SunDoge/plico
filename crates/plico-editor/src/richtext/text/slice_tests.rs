use super::*;

#[test]
fn paragraph_range_walk_matches_random_access_after_splice() {
    let original = Text::new(&format!("start\n\n{}\n日本語\nlast", "🙂".repeat(2056)));
    let inserted = original.replace(6..6, &Text::new("café\na\n\n"));
    for text in [&original, &inserted] {
        let count = text.paragraph_count();
        for start in 0..=count {
            for end in start..=count {
                let mut actual = text.paragraph_ranges_in(start..end);
                for index in start..end {
                    let (range, paragraph) = actual.next().unwrap();
                    let (offset, leaf) = text.leaf_at(index);
                    assert_eq!(range, offset..offset + leaf.runes - 1);
                    assert!(std::ptr::eq(paragraph, text.paragraph(index).unwrap()));
                }
                assert!(actual.next().is_none());
            }
        }
    }
}

fn copy_slice(text: &Text, range: Range<usize>) -> Text {
    let range = range.start.min(text.len())..range.end.min(text.len());
    if range.is_empty() {
        return Text::default();
    }
    let (first, mut start, _) = text.locate(range.start);
    let (last, _, _) = text.locate(range.end);
    let leaves: Vec<_> = text
        .0
        .range(first, last + 1)
        .map(|paragraph| {
            let len = paragraph.len();
            let mut runs = Vec::new();
            paragraph.append_range(
                range.start.saturating_sub(start)..range.end.saturating_sub(start).min(len),
                &mut runs,
            );
            start += len + 1;
            leaf(Paragraph {
                style: paragraph.style.clone(),
                runs,
                end_attributes: paragraph.end_attributes.clone(),
            })
        })
        .collect();
    Text(sequence::build(&leaves).unwrap())
}

#[test]
fn reading_ranges_matches_attributed_slices_across_runs_and_separators() {
    use crate::richtext::{Attachment, OBJECT_REPLACEMENT};

    let long = Paragraph {
        runs: (0..226)
            .map(|i| {
                Run::new(
                    "café 日本語 e\u{301} العربية",
                    Attributes {
                        italic: i % 2 == 0,
                        ..Default::default()
                    },
                )
            })
            .collect(),
        ..Default::default()
    };
    let object = Paragraph {
        runs: vec![Run::new(
            OBJECT_REPLACEMENT,
            Attributes {
                attachment: Some(Attachment {
                    image: None,
                    width: 12.,
                    height: 14.,
                    name: "image".into(),
                    url: "local".into(),
                }),
                ..Default::default()
            },
        )],
        ..Default::default()
    };
    let text = Text::from_paragraphs([
        Paragraph::default(),
        long,
        object,
        Paragraph {
            runs: vec![Run::new("plain ASCII ".repeat(60), Attributes::default())],
            ..Default::default()
        },
        Paragraph::default(),
    ]);
    for step in 0..768 {
        let a = step * 1_713 % (text.len() + 1);
        let b = (a + step % 121).min(text.len());
        let expected = copy_slice(&text, a..b);
        assert_eq!(text.text_in(a..b), expected.to_string());
        assert_eq!(text.slice(a..b), expected);
    }
    for index in 1..text.paragraph_count() {
        let separator = text.leaf_at(index).0;
        for range in [
            separator - 1..separator,
            separator - 1..separator + 1,
            separator..usize::MAX,
        ] {
            let expected = copy_slice(&text, range.clone());
            assert_eq!(text.text_in(range.clone()), expected.to_string());
            assert_eq!(text.slice(range), expected);
        }
    }
    assert_eq!(text.text_in(0..usize::MAX), text.to_string());
    assert_eq!(text.text_in(usize::MAX..usize::MAX), "");
    assert_eq!(text.text_in(Range { start: 12, end: 9 }), "");
    let full = text.slice(0..text.len());
    assert!(full.same(&text));
    let middle = text.slice(1..text.len() - 1);
    assert!(Arc::ptr_eq(text.leaf_at(2).1, middle.leaf_at(1).1));
}

#[test]
#[ignore = "manual CPU benchmark for retaining attributed selections"]
fn profile_richtext_attributed_slice() {
    use std::{hint::black_box, time::Instant};

    let paragraphs = 8_192;
    let text = Text::from_paragraphs((0..paragraphs).map(|i| Paragraph {
        runs: vec![Run::new(
            "café 日本語 🙂 ".repeat(6),
            Attributes {
                italic: i % 2 == 0,
                ..Default::default()
            },
        )],
        ..Default::default()
    }));
    let mut times = [Vec::with_capacity(60), Vec::with_capacity(60)];
    for step in 0..72 {
        let first = 14 + step * 39;
        let range = text.leaf_at(first).0 + 5..text.leaf_at(first + 4_095).0 + 52;
        let mut results = [Text::default(), Text::default()];
        for path in [step % 2, 1 - step % 2] {
            let start = Instant::now();
            results[path] = black_box(if path == 0 {
                copy_slice(&text, range.clone())
            } else {
                text.slice(range.clone())
            });
            if step >= 12 {
                times[path].push(start.elapsed());
            }
        }
        assert_eq!(results[0], results[1]);
        assert!(Arc::ptr_eq(
            results[1].leaf_at(100).1,
            text.leaf_at(first + 100).1
        ));
    }
    for (label, samples) in ["copy", "retain"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[30], samples[57]);
    }
}

#[test]
#[ignore = "manual CPU benchmark for reading small ranges in a long rich-text paragraph"]
fn profile_richtext_range_reads() {
    use std::{hint::black_box, time::Instant};

    let text = Text::new("Plico café עברית العربية 漢字 🙂 e\u{301}𐐷 ".repeat(4_000));
    let mut times = [Vec::with_capacity(80), Vec::with_capacity(80)];
    for step in 0..90 {
        let caret = text.len() / 2 + step * 593;
        let ranges = [caret.saturating_sub(1024)..caret, caret..caret + 1024];
        let mut results = [
            [String::new(), String::new()],
            [String::new(), String::new()],
        ];
        for path in [step % 2, 1 - step % 2] {
            let start = Instant::now();
            for (result, range) in results[path].iter_mut().zip(&ranges) {
                *result = black_box(if path == 0 {
                    copy_slice(&text, range.clone()).to_string()
                } else {
                    text.text_in(range.clone())
                });
            }
            let elapsed = start.elapsed();
            if step >= 10 {
                times[path].push(elapsed);
            }
        }
        assert_eq!(results[0], results[1]);
    }
    for (label, samples) in ["attributed slice", "direct range"]
        .into_iter()
        .zip(&mut times)
    {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[40], samples[76]);
    }
}
