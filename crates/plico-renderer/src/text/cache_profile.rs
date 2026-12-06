use super::*;
use std::{hint::black_box, time::Instant};

#[test]
#[ignore = "Release benchmark for warm styled layout cache hits"]
fn profile_styled_text_cache_hits() {
    for span_count in [0, 3, 128] {
        let phrase = "Plico 文本 ";
        let text: Arc<str> = phrase.repeat(span_count.max(1)).into();
        let runs: Arc<[TextRun]> = (0..span_count)
            .map(|index| TextRun {
                range: (index * phrase.len())..((index + 1) * phrase.len()),
                font_size: 16.,
                font_weight: if index % 2 == 0 { 400. } else { 600. },
                font_italic: index % 3 == 1,
                line_height: None,
                strikethrough: index % 5 == 1,
                color: [64, 96, index as u8, 255],
            })
            .collect::<Vec<_>>()
            .into();
        let mut context = TextContext::new();
        let mut lookup = || {
            layout_text_styled_with_spacing(
                &mut context,
                Arc::clone(black_box(&text)),
                16.,
                400.,
                false,
                0.,
                None,
                TextAlign::Start,
                [0, 0, 0, 255],
                Arc::clone(black_box(&runs)),
                None,
                Some(540.),
            )
        };
        let retained = lookup();
        let mut samples = Vec::with_capacity(200);
        for iteration in 0..220 {
            let start = Instant::now();
            for _ in 0..256 {
                assert!(Arc::ptr_eq(&retained, &lookup()));
            }
            if iteration >= 20 {
                samples.push(start.elapsed());
            }
        }
        samples.sort_unstable();
        eprintln!(
            "{span_count} spans, 256 hits: p50 {:?} p95 {:?}",
            samples[100], samples[190]
        );
    }
}

#[test]
fn independently_allocated_spans_share_layout_cache_entries() {
    let mut context = TextContext::new();
    let span = TextRun {
        range: 0..5,
        font_size: 18.,
        font_weight: 600.,
        font_italic: false,
        line_height: None,
        strikethrough: false,
        color: [64, 96, 128, 255],
    };
    let layout = |context: &mut TextContext, run: TextRun| {
        layout_text_styled_with_spacing(
            context,
            Arc::from("Plico styled text"),
            16.,
            400.,
            false,
            0.,
            None,
            TextAlign::Start,
            [0, 0, 0, 255],
            Arc::from([run]),
            None,
            Some(240.),
        )
    };
    let first = layout(&mut context, span.clone());
    assert!(Arc::ptr_eq(&first, &layout(&mut context, span.clone())));
    let different = layout(
        &mut context,
        TextRun {
            strikethrough: true,
            ..span
        },
    );
    assert!(!Arc::ptr_eq(&first, &different));
}
