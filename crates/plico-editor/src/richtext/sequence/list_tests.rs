use super::*;
use crate::richtext::{Attributes, ParagraphStyle, Run, Text};

fn paragraph(list: ListKind, indent: u8) -> Paragraph {
    Paragraph {
        style: ParagraphStyle {
            list,
            indent,
            ..Default::default()
        },
        runs: vec![Run::new("row", Attributes::default())],
        ..Default::default()
    }
}

fn scan(text: &Text, index: usize, indent: u8) -> usize {
    let mut number = 1;
    for previous in (0..index).rev() {
        let previous = &text.paragraph(previous).unwrap().style;
        if previous.list != ListKind::Numbers || previous.indent < indent {
            break;
        }
        number += usize::from(previous.indent == indent);
    }
    number
}

#[test]
fn list_numbers_match_backward_scan_after_formatting_and_splices() {
    use ListKind::*;

    let styles = [
        (Numbers, 0),
        (Numbers, 2),
        (Numbers, 2),
        (Numbers, 1),
        (Numbers, 3),
        (Numbers, 1),
        (Numbers, 0),
        (Bullets, 2),
        (Numbers, 0),
        (Numbers, 1),
        (Tasks, 0),
        (Numbers, 1),
        (None, 0),
        (Numbers, 0),
        (Numbers, 8),
    ];
    let original = Text::from_paragraphs(
        styles
            .into_iter()
            .cycle()
            .take(257)
            .map(|(list, indent)| paragraph(list, indent)),
    );
    let start = original.leaf_at(56).0;
    let end = original.leaf_at(59).0;
    let inserted = Text::from_paragraphs([paragraph(Numbers, 1), paragraph(Numbers, 3)]);
    let edited = original.replace(start..end, &inserted);
    let formatted = edited.format_paragraph_indices(40..60, |style| {
        style.list = Numbers;
        style.indent = 2;
    });
    let [first, nested, resumed, next_list] = [0, 2, 6, 8];
    assert_eq!(original.list_number(first, 0), 1);
    assert_eq!(original.list_number(nested, 2), 2);
    assert_eq!(original.list_number(resumed, 0), 2);
    assert_eq!(original.list_number(next_list, 0), 1);
    for text in [&original, &edited, &formatted] {
        for (index, paragraph) in text.paragraphs().enumerate() {
            if paragraph.style.list == Numbers {
                let depth = paragraph.style.indent;
                assert_eq!(
                    text.list_number(index, depth),
                    scan(text, index, depth),
                    "row {index}"
                );
            }
        }
    }
}

#[test]
fn cached_list_numbers_match_the_scan_in_a_long_nested_list() {
    let count = 32_768;
    let text = Text::from_paragraphs(
        (0..count).map(|i| paragraph(ListKind::Numbers, u8::from(i % 3 != 0))),
    );
    for step in 0..80 {
        let first = count / 2 + (step * 187) % (count / 2 - 16);
        for index in first..first + 16 {
            let depth = u8::from(index % 3 != 0);
            assert_eq!(text.list_number(index, depth), scan(&text, index, depth));
        }
    }
}
