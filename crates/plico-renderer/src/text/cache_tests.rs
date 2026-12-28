use super::*;

#[test]
fn independently_allocated_spans_share_layout_cache_entries() {
    let mut context = TextContext::new();
    let span = TextRun {
        font_weight: 600.,
        ..TextRun::new(0..5, 18., [64, 96, 128, 255])
    };
    let layout = |context: &mut TextContext, run: TextRun| {
        context.layout_portable(ParagraphRequest {
            runs: Arc::from([run]),
            width: Some(240.),
            ..context.text_request(Arc::from("Plico styled text"), 16.)
        })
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
