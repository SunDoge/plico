use super::*;
use crate::richtext::editor::layout::{Shaped, shape};
use crate::richtext::{Attachment, Attributes, Paragraph, Run, Text};
use plico::{Align, Color, Theme};
use plico_renderer::TextContext;

fn sample(count: usize, wrap: bool) -> Text {
    let mut runs = Vec::new();
    for index in 0..count {
        let phrase = if wrap {
            "café עברית العربية e\u{301}🙂 "
        } else {
            "café עברית العربية e\u{301}🙂\u{2028}"
        };
        let text = phrase.repeat(if index % 29 == 0 { 16 } else { 1 });
        let code = index % 2 == 0;
        runs.push(Run::new(
            text,
            Attributes {
                code,
                background: (!code).then_some(Color::Accent),
                size: if index % 7 == 0 { 23. } else { 0. },
                ..Default::default()
            },
        ));
        if index % 31 == 0 {
            runs.push(Run::new(
                "\u{fffc}",
                Attributes {
                    attachment: Some(Attachment {
                        image: None,
                        width: 21.,
                        height: 40.,
                        name: "inline".into(),
                        url: "local".into(),
                    }),
                    ..Default::default()
                },
            ));
        }
    }
    let mut paragraph = Paragraph {
        runs,
        ..Default::default()
    };
    paragraph.style.align = Align::Center;
    Text::from_paragraphs([paragraph])
}

fn geometry(
    paragraph: &Shaped,
    spans: &[BackgroundSpan],
    y: Range<f64>,
    mut record: impl FnMut(Rect, u32, bool),
) {
    for (range, color, code) in spans {
        paragraph.selection_lines.geometry_in(
            &paragraph.layout,
            range.clone(),
            y.clone(),
            |rect| {
                record(rect, *color, *code);
            },
        );
    }
}

#[test]
fn visible_backgrounds_match_full_geometry_with_bidi_wrap_and_inline_boxes() {
    let mut tcx = TextContext::new();
    let theme = Theme::default();
    for wrap in [false, true] {
        let text = sample(89, wrap);
        let mut paragraph = shape(&mut tcx, &text, 0, 190., theme);
        assert!(paragraph.layout.len() > 32);
        let style = &text.paragraph(0).unwrap().style;
        for width in [190., 357.] {
            paragraph.rewrap(width, style, theme);
            let height = f64::from(paragraph.layout.height());
            for step in -1..=65 {
                let top = f64::from(step) / 64. * height;
                let y = top + 0.125..top + 87.625;
                let candidates = paragraph.selection_lines.visible_spans(
                    &paragraph.layout,
                    &paragraph.backgrounds,
                    &y,
                    |(range, ..)| range,
                );
                let mut actual = Vec::new();
                let mut expected = Vec::new();
                geometry(&paragraph, candidates, y.clone(), |rect, tint, code| {
                    actual.push((rect, tint, code));
                });
                geometry(&paragraph, &paragraph.backgrounds, y, |rect, tint, code| {
                    expected.push((rect, tint, code));
                });
                assert_eq!(actual, expected, "width {width}, step {step}");
            }
        }
    }
}

#[test]
#[ignore = "manual CPU benchmark for rich-text span culling"]
fn profile_richtext_background_culling() {
    use std::{hint::black_box, time::Instant};

    let mut tcx = TextContext::new();
    let text = sample(8_192, true);
    let paragraph = shape(&mut tcx, &text, 0, 400., Theme::default());
    let mut times = [Vec::with_capacity(120), Vec::with_capacity(120)];
    let mut counts = Vec::with_capacity(120);
    let span_count = paragraph.backgrounds.len();
    assert!(span_count >= 8_192);
    for step in 0..140 {
        let top = f64::from(paragraph.layout.height()) * (step + 1) as f64 / 142.;
        let y = top + 0.125..top + 240.125;
        let mut visible = [0; 2];
        for path in [step % 2, 1 - step % 2] {
            let start = Instant::now();
            let spans = if path == 0 {
                &paragraph.backgrounds
            } else {
                paragraph.selection_lines.visible_spans(
                    &paragraph.layout,
                    &paragraph.backgrounds,
                    &y,
                    |(range, ..)| range,
                )
            };
            geometry(
                &paragraph,
                black_box(spans),
                y.clone(),
                |rect, tint, code| {
                    black_box((rect, tint, code));
                    visible[path] += 1;
                },
            );
            let elapsed = start.elapsed();
            if step >= 20 {
                times[path].push(elapsed);
                if path == 1 {
                    counts.push(spans.len());
                }
            }
        }
        assert_eq!(visible[0], visible[1]);
        assert!(visible[1] > 0);
    }
    counts.sort_unstable();
    eprintln!("{span_count} spans, median {} candidates", counts[60]);
    for (label, samples) in ["full", "indexed"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[60], samples[114]);
    }
}
