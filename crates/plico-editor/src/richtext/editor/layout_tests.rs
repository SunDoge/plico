use super::*;
use crate::richtext::{Attributes, Document, Run};
use plico_renderer::PaintContext;

#[test]
fn rewrapping_matches_fresh_shaping_with_bidi_styles_and_images() {
    let document = Document::new(Text::from_paragraphs([
        Paragraph {
            style: ParagraphStyle {
                align: Align::Center,
                quote: true,
                ..ParagraphStyle::default()
            },
            runs: vec![
                Run::new("Plico cafe\u{301} עברית العربية 🙂 ", Attributes::default()),
                Run::new(
                    "Longer emphasis 漢字 ",
                    Attributes {
                        size: 21.,
                        italic: true,
                        strikethrough: true,
                        ..Attributes::default()
                    },
                ),
            ],
            ..Paragraph::default()
        },
        Paragraph {
            style: ParagraphStyle {
                code_block: true,
                ..ParagraphStyle::default()
            },
            runs: vec![Run::new("code with attachment", Attributes::default())],
            ..Paragraph::default()
        },
    ]));
    let text = document.text();
    let insertion = text.paragraph(0).unwrap().len();
    document.set_selection(insertion, insertion);
    document.insert_attachment(Attachment {
        image: None,
        width: 420.,
        height: 160.,
        name: "Diagram".into(),
        url: "local".into(),
    });
    let text = document.text();
    let mut tcx = TextContext::new();
    let theme = Theme::default();
    for index in 0..text.paragraph_count() {
        let paragraph = text.paragraph(index).unwrap();
        let mut reused = shape(&mut tcx, &text, index, 330., theme);
        // Keep a strong layout reference alive, as a consumer of retained
        // text can do while submitting the previous frame.
        let original = reused.layout.clone();
        let original_height = original.height();
        for width in [111.5, 298., 513., 111.5, 330.] {
            reused.rewrap(width, &paragraph.style, theme);
            let fresh = shape(&mut tcx, &text, index, width, theme);
            assert_eq!(original.height(), original_height);
            assert_eq!(reused.height, fresh.height);
            assert_eq!(reused.layout.len(), fresh.layout.len());
            for (a, b) in reused.layout.lines().zip(fresh.layout.lines()) {
                assert_eq!(a.text_range(), b.text_range());
                assert_eq!(a.metrics(), b.metrics());
            }
            assert_eq!(
                reused.positioned_attachments.len(),
                fresh.positioned_attachments.len()
            );
            for (a, b) in reused
                .positioned_attachments
                .iter()
                .zip(&fresh.positioned_attachments)
            {
                assert_eq!(
                    (a.id, a.x, a.y, a.width, a.height),
                    (b.id, b.x, b.y, b.width, b.height)
                );
            }
            for rune in 0..=paragraph.len() {
                for affinity in [Affinity::Upstream, Affinity::Downstream] {
                    let a = reused.cursor(rune, affinity).geometry(&reused.layout, 1.);
                    let b = fresh.cursor(rune, affinity).geometry(&fresh.layout, 1.);
                    assert_eq!((a.x0, a.x1, a.y0, a.y1), (b.x0, b.x1, b.y0, b.y1));
                }
            }
            let mut draw = |shaped: &Shaped| {
                let mut paint = PaintContext::new(width, 400., 1.5, &mut tcx);
                paint.draw_text_layout(&shaped.layout, [shaped.left.into(), shaped.above.into()]);
                paint.finish().flattened()
            };
            assert_eq!(draw(&reused), draw(&fresh));
        }
    }
}

#[test]
#[ignore = "manual benchmark of line breaking versus shaping on resize"]
fn profile_rich_text_rewrap() {
    use std::{hint::black_box, time::Instant};

    let text = Text::new("Plico café 漢字 🙂 עברית العربية ".repeat(10_000));
    let style = &text.paragraph(0).unwrap().style;
    let theme = Theme::default();
    let mut tcx = TextContext::new();
    let mut retained = shape(&mut tcx, &text, 0, 440., theme);
    let mut timings = [Vec::new(), Vec::new()];
    for step in 0..12 {
        let width = 320. + 127.5 * (step % 3) as f32;
        for trial in 0..2 {
            let mode = (step % 2) ^ trial;
            let start = Instant::now();
            if mode == 0 {
                black_box(shape(&mut tcx, &text, 0, width, theme));
            } else {
                retained.rewrap(width, style, theme);
                black_box(&retained);
            }
            timings[mode].push(start.elapsed());
        }
    }
    for sample in &mut timings {
        sample.sort_unstable();
    }
    eprintln!(
        "full shape p50 {:.3?}; rewrap p50 {:.3?}",
        timings[0][6], timings[1][6]
    );
}
