use plico_text::{FixedTextEngine, ParagraphEngine, ParagraphRequest};

#[test]
fn break_all_fills_the_line_and_preserves_source_offsets() {
    let mut r = ParagraphRequest::new("ab cdef", 10.);
    r.width = Some(25.);
    let words = FixedTextEngine.layout(r.clone().into()).unwrap();
    assert_eq!(words.line_range_at(0.), Some(0..3));
    r.break_all = true;
    let p = FixedTextEngine.layout(r.clone().into()).unwrap();
    assert_eq!(p.line_range_at(0.), Some(0..5));
    assert_eq!(p.line_range_at(10.), Some(5..7));
    assert_eq!(p.caret_rect(5), Some([0., 10., 1., 20.]));
    assert_eq!(p.hit_test(5., 12.), 6);
    assert_eq!(
        p.selection_rects(4..6),
        [[20., 0., 25., 10.], [0., 10., 5., 20.]]
    );
    r.wrap = false;
    let single = FixedTextEngine.layout(r.into()).unwrap();
    assert_eq!(single.metrics().width, 35.);
    assert_eq!(single.metrics().height, 10.);
}

#[test]
fn graphemes_remain_atomic_even_when_wider_than_a_line() {
    for cluster in ["e\u{301}", "👩‍💻", "🇨🇳", "中"] {
        let mut r = ParagraphRequest::new(format!("{cluster}x"), 10.);
        r.break_all = true;
        r.width = Some(5.);
        let p = FixedTextEngine.layout(r.into()).unwrap();
        assert_eq!(p.line_range_at(0.), Some(0..cluster.len()));
        assert_eq!(p.hit_test(0., 10.), cluster.len());
    }
}

#[test]
fn hard_breaks_and_fallback_baselines_are_deterministic() {
    let p = FixedTextEngine
        .layout(ParagraphRequest::new("x\r\n\nع", 10.).into())
        .unwrap();
    assert_eq!(p.line_range_at(12.), Some(3..3));
    assert_eq!(p.metrics().baselines, [Some(8.), Some(30.)]);
    assert_eq!(p.metrics().height, 32.);
}
