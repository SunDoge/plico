#![cfg(any(
    all(target_os = "linux", feature = "linux-text"),
    all(target_os = "macos", feature = "macos-text"),
    all(target_os = "windows", feature = "windows-text")
))]

use plico_text::{ParagraphRequest, TextRun, TextSystem};
use std::rc::Rc;

#[test]
fn paragraph_geometry_and_cache_work_without_a_renderer() {
    let mut system = TextSystem::new().unwrap();
    let mut request = ParagraphRequest::new("Hello 世界 🙂\nabc العربية", 18.);
    request.width = Some(180.);
    let p = system.layout(request.clone()).unwrap();
    let metrics = p.metrics();
    assert!(metrics.width > 0. && metrics.height > metrics.first_line_height);
    assert!(metrics.baselines[0].unwrap() < metrics.baselines[1].unwrap());
    assert!(metrics.intrinsic[1] >= metrics.intrinsic[0]);
    let caret = p.caret_rect(1).unwrap();
    let y = (caret[1] + caret[3]) * 0.5;
    assert_eq!(p.hit_test(caret[0], y), 1);
    assert!(p.line_range_at(y).unwrap().contains(&1));
    assert!(p.selection_rects(1..request.text.len()).len() >= 2);
    let mut painter = system.clone();
    request.color = [200, 0, 0, 255];
    assert!(Rc::ptr_eq(&p, &painter.layout(request.clone()).unwrap()));
    let stats = system.cache_stats();
    assert_eq!(stats.layouts, 1);
    assert_eq!((stats.hits, stats.misses), (1, 1));
    assert!(stats.layout_bytes > 0);
    assert!(!system.set_device_scale(f64::NAN));
    assert!(system.set_device_scale(1.5));
    assert!(!system.set_device_scale(1.5));
    assert!(system.layout(request.clone()).unwrap().geometry().size[0] > 0.);
    assert!(Rc::ptr_eq(&p, &painter.layout(request.clone()).unwrap()));
    system.clear();
    let cleared = painter.cache_stats();
    assert_eq!((cleared.layouts, cleared.layout_bytes), (0, 0));
    assert!(cleared.hits > stats.hits);
    assert_eq!(p.caret_rect(1).unwrap(), caret);
    assert!(!Rc::ptr_eq(&p, &painter.layout(request).unwrap()));
}

#[test]
fn wrap_decorations_and_invalid_utf8_boundaries() {
    let mut system = TextSystem::new().unwrap();
    let mut request = ParagraphRequest::new("écho one two three four five six seven", 16.);
    request.width = Some(90.);
    request.runs = vec![TextRun {
        range: 0..request.text.len(),
        font_size: 16.,
        font_weight: 600.,
        font_italic: false,
        line_height: None,
        strikethrough: true,
        color: [80, 0, 0, 255],
    }]
    .into();
    let p = system.layout(request.clone()).unwrap();
    let mut lines = Vec::new();
    request.visit_strikethroughs(p.as_ref(), &mut |[x, y, right, bottom], color| {
        assert!(right > x && bottom > y);
        assert_eq!(color, request.runs[0].color);
        lines.push(y);
    });
    assert!(lines.iter().any(|y| *y > lines[0]));
    std::sync::Arc::make_mut(&mut request.runs)[0].range.start = 1;
    assert!(system.layout(request).is_err());
}

#[test]
fn failed_registration_does_not_poison_layout_or_the_font_collection() {
    use plico_text::FontAsset;
    let mut system = TextSystem::new().unwrap();
    let request = ParagraphRequest::new("Heading", 16.);
    let before = system.layout(request.clone()).unwrap();
    assert!(
        system
            .register_font(&FontAsset::new(vec![1, 2, 3]))
            .is_err()
    );
    assert_eq!(system.cache_stats().font_bytes, 0);
    let after = system.layout(request).unwrap();
    assert!(Rc::ptr_eq(&before, &after));
    let asset = FontAsset::from_static(include_bytes!(
        "../../../backend/examples/web-preview/public/DejaVuSans.ttf"
    ))
    .with_family("Plico private test");
    system.register_font(&asset).unwrap();
    let mut request = ParagraphRequest::new("12345", 18.);
    request.family = "Plico private test".into();
    let first = system.layout(request.clone()).unwrap();
    system.register_font(&asset.clone()).unwrap();
    assert!(Rc::ptr_eq(&first, &system.layout(request.clone()).unwrap()));
    let same_bytes = FontAsset::new(asset.bytes().to_vec()).with_family("Plico private test");
    system.clone().register_font(&same_bytes).unwrap();
    let stats = system.cache_stats();
    assert_eq!((stats.fonts, stats.font_bytes), (1, asset.bytes().len()));
    assert!(Rc::ptr_eq(&first, &system.layout(request).unwrap()));
}

#[test]
fn break_all_changes_cached_native_line_boundaries() {
    let mut system = TextSystem::new().unwrap();
    let mut r = ParagraphRequest::new("ab cdef", 20.);
    let width = system
        .layout(ParagraphRequest::new("ab cd", 20.))
        .unwrap()
        .metrics()
        .width;
    r.width = Some(width + 0.5);
    let words = system.layout(r.clone()).unwrap();
    let old = r.fingerprint();
    r.break_all = true;
    assert_ne!(old, r.fingerprint());
    let chars = system.layout(r.clone()).unwrap();
    assert!(chars.line_range_at(0.).unwrap().end > words.line_range_at(0.).unwrap().end);
    r.wrap = false;
    let single = system.layout(r).unwrap();
    assert_eq!(single.line_range_at(0.), Some(0..7));
}
