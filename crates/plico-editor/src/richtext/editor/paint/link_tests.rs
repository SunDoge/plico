use super::*;
use crate::richtext::editor::layout::shape;
use crate::richtext::{Attachment, Attributes, Paragraph, Run};
use plico::{Align, Theme};
use plico_renderer::TextContext;

fn document(count: usize) -> Text {
    let mut runs = Vec::new();
    for index in 0..count {
        let label = match index % 11 {
            0 => "café עברית e\u{301}🙂 日本語 العربية ".repeat(12),
            1 => "硬換行\u{2028}link".to_owned(),
            _ => "café 日本語 עברית e\u{301}🙂".to_owned(),
        };
        runs.push(Run::new(
            label,
            Attributes {
                link: format!("link-{index}"),
                size: if index % 7 == 0 { 23. } else { 0. },
                ..Default::default()
            },
        ));
        if index % 2 == 0 {
            runs.push(Run::new(" / ", Attributes::default()));
        }
        if index % 31 == 0 {
            runs.push(Run::new(
                "\u{fffc}",
                Attributes {
                    attachment: Some(Attachment {
                        image: None,
                        width: 24.,
                        height: 38.,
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

fn link_rects(paragraph: &Shaped, index: usize) -> Vec<Rect> {
    let (range, _) = &paragraph.links[index];
    let mut rects = Vec::new();
    paragraph.selection_lines.geometry_in(
        &paragraph.layout,
        range.clone(),
        0. ..f64::from(paragraph.layout.height()),
        |rect| {
            if rect.width() > 0. && rect.height() > 0. {
                rects.push(rect);
            }
        },
    );
    rects
}

#[test]
fn indexed_link_hits_match_full_geometry_at_wrap_and_bidi_boundaries() {
    let mut text_context = TextContext::new();
    let theme = Theme::default();
    let text = document(96);
    let mut paragraph = shape(&mut text_context, &text, 0, 184., theme);
    let style = &text.paragraph(0).unwrap().style;
    for width in [184., 371.] {
        paragraph.rewrap(width, style, theme);
        assert!(paragraph.layout.len() > 32);
        for index in (0..paragraph.links.len()).step_by(5) {
            let rects = link_rects(&paragraph, index);
            assert!(!rects.is_empty());
            for rect in [rects[0], *rects.last().unwrap()] {
                let center = rect.center();
                let points = [
                    center,
                    kurbo::Point::new(rect.x0, center.y),
                    kurbo::Point::new(rect.x0 - 0.125, center.y),
                    kurbo::Point::new(rect.x1, center.y),
                    kurbo::Point::new(rect.x1 + 0.125, center.y),
                    kurbo::Point::new(center.x, rect.y0),
                    kurbo::Point::new(center.x, rect.y1),
                ];
                assert!(link_at_spans(&paragraph, &paragraph.links, center).is_some());
                for point in points {
                    assert_eq!(
                        link_at_local(&paragraph, point),
                        link_at_spans(&paragraph, &paragraph.links, point),
                        "width {width}, link {index}, point {point:?}",
                    );
                }
            }
        }
        assert_eq!(link_at_local(&paragraph, kurbo::Point::new(7., -1.)), None);
    }
}

#[test]
fn sparse_queries_match_full_link_hit_testing_in_a_dense_paragraph() {
    let mut text_context = TextContext::new();
    let text = document(8_192);
    let paragraph = shape(&mut text_context, &text, 0, 400., Theme::default());
    let count = paragraph.links.len();
    assert_eq!(count, 8_192);
    for step in [0, 19, 69, 139] {
        let rects = link_rects(&paragraph, count * (step + 1) / 141);
        let point = rects[rects.len() / 2].center();
        let expected = link_at_spans(&paragraph, &paragraph.links, point);
        assert!(expected.is_some());
        assert_eq!(link_at_local(&paragraph, point), expected);
    }
}
