use super::*;
use crate::richtext::{ParagraphStyle, Run, Text};

fn paragraph(text: &str, id: &str) -> Paragraph {
    Paragraph {
        style: ParagraphStyle {
            id: id.into(),
            ..Default::default()
        },
        runs: vec![Run::new(
            text,
            Attributes {
                italic: true,
                ..Default::default()
            },
        )],
        ..Default::default()
    }
}

#[test]
fn paste_reuses_unnamed_interior_paragraphs_and_strips_source_ids() {
    let document = Text::from_paragraphs([
        paragraph("head tail", "target"),
        paragraph("keep", "untouched"),
    ]);
    let fragment = Text::from_paragraphs([
        paragraph("a", "foreign-first"),
        paragraph("日本語🙂", ""),
        paragraph("name", "foreign-mid"),
        paragraph("b", "foreign-last"),
    ]);
    let pasted = document.replace(5..5, &fragment);
    assert_eq!(pasted.to_string(), "head a\n日本語🙂\nname\nbtail\nkeep");
    assert_eq!(pasted.paragraph(0).unwrap().style.id, "target");
    for index in 1..4 {
        assert!(pasted.paragraph(index).unwrap().style.id.is_empty());
    }
    assert!(pasted.paragraph(2).unwrap().runs[0].attributes.italic);
    assert!(Arc::ptr_eq(fragment.leaf_at(1).1, pasted.leaf_at(1).1));
    assert!(!Arc::ptr_eq(fragment.leaf_at(2).1, pasted.leaf_at(2).1));
    assert!(Arc::ptr_eq(document.leaf_at(1).1, pasted.leaf_at(4).1));
    assert_eq!(fragment.paragraph(2).unwrap().style.id, "foreign-mid");

    // Two copies can share immutable unnamed leaves. Editing one must not
    // change either the other copy or the original fragment.
    let twice = pasted.replace(0..0, &fragment);
    let other = twice.leaf_at(4).0;
    let edited = twice.replace_string(other..other + 4, "different", Attributes::default());
    assert_eq!(edited.paragraph(1).unwrap().runs[0].text, "日本語🙂");
    assert_eq!(edited.paragraph(4).unwrap().runs[0].text, "different");
    assert_eq!(twice.paragraph(4).unwrap().runs[0].text, "日本語🙂");
}

#[test]
fn large_fragments_with_and_without_source_ids_match_a_copy() {
    let count = 4_096;
    let label = "café 日本語 🙂 ".repeat(12);
    let fragments = [false, true].map(|named| {
        let rows: Vec<_> = (0..count)
            .map(|i| {
                leaf(paragraph(
                    &label,
                    if named && i % 97 == 0 { "source" } else { "" },
                ))
            })
            .collect();
        build(&rows).unwrap()
    });
    let target = leaf(paragraph("original", "target"));
    let first = leaf(paragraph("merged first", "target"));
    let last = leaf(paragraph("merged last", ""));
    for fragment in fragments {
        let mut rows = Vec::with_capacity(count);
        rows.push(first.clone());
        for paragraph in fragment.range(1, count - 1) {
            let mut paragraph = paragraph.clone();
            paragraph.style.id.clear();
            rows.push(leaf(paragraph));
        }
        rows.push(last.clone());
        let expected = replace(&target, 0, 1, &rows);
        let actual = paste(&target, 0..1, &fragment, first.clone(), last.clone());
        assert_eq!(actual.runes, expected.runes);
        assert!(actual.range(0, count).eq(expected.range(0, count)));
    }
}
