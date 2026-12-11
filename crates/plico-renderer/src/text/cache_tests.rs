use super::*;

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
