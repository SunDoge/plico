use super::*;

#[test]
fn clearing_the_atlas_recreates_the_same_working_set() {
    let mut atlas = Atlas::new().unwrap();
    let text = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789 àçü 中文🙂";
    let glyphs: Vec<_> = [14., 19.25, 29.5]
        .into_iter()
        .flat_map(|size| atlas.shape(text, size, 400).unwrap())
        .collect();
    let fill = |atlas: &mut Atlas| {
        for glyph in &glyphs {
            for phase in 0..4 {
                atlas.get(glyph, phase).unwrap();
            }
        }
        atlas.entry_count()
    };
    let misses = fill(&mut atlas);
    assert!(misses > 700);
    atlas.clear();
    assert_eq!(fill(&mut atlas), misses);
}

#[test]
fn explicit_leading_aligns_fallback_ellipsis_and_editing() {
    let context = LayoutContext::new().unwrap();
    let height = 21.;
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        let mut req = crate::text::TextRequest::new("Accounts");
        req.family = "Noto Sans, Noto Sans CJK SC, sans-serif";
        req.size = 15.;
        req.scale = scale;
        let options = LayoutOptions {
            line_height: Some(height),
            ..Default::default()
        };
        let baseline = context.layout_styled(&req, options).unwrap().baseline;
        req.text = "A 个人账户\n\n安全 Settings\nOffice 365 收件箱\nB";
        let full = context.layout_styled(&req, options).unwrap();
        let lines = full.line_metrics();
        assert_eq!(lines.len(), 5);
        assert_eq!(full.logical_size[1], 5. * height);
        let mut start = 0;
        for (i, content) in req.text.split('\n').enumerate() {
            let y = i as f64 * height;
            assert_eq!(lines[i][1], y);
            assert_eq!(lines[i][3], height);
            assert!((lines[i][4] - (baseline + y)).abs() < 1e-5);
            let range = start..start + content.len();
            assert_eq!(full.line_range_at(y + 0.01), Some(range.clone()));
            assert_eq!(full.line_range_at(y + height - 0.01), Some(range.clone()));
            let [x, top, _, h] = full.caret_rect(start).unwrap();
            assert_eq!([top, h], [y, height]);
            assert_eq!(full.hit_test(x, y + height / 2.), Some(start));
            for rect in full.selection_rects(range.clone()).unwrap() {
                assert_eq!([rect[1], rect[3]], [y, height]);
            }
            start = range.end + 1;
        }
        for glyph in full.glyphs() {
            let line = (glyph.y / scale - baseline) / height;
            assert!((line - line.round()).abs() < 1e-5, "{scale}: {line}");
        }
        let clipped = context
            .layout_styled(
                &req,
                LayoutOptions {
                    max_lines: 3,
                    ..options
                },
            )
            .unwrap();
        assert_eq!(clipped.logical_size[1], height * 3.);
        let end = clipped.clip.as_ref().unwrap().end;
        let [_, y, _, h] = clipped.caret_rect(end).unwrap();
        assert_eq!([y, h], [height * 2., height]);
        assert_eq!(clipped.hit_test(0., 1000.), Some(end));
        req.text = "This long label has to be truncated";
        req.width = Some(88.);
        let short = context
            .layout_styled(
                &req,
                LayoutOptions {
                    max_lines: 1,
                    ellipsis: true,
                    ..options
                },
            )
            .unwrap();
        assert_eq!(short.logical_size[1], height);
        assert_eq!(short.baseline, baseline);
    }
}

#[test]
fn fixed_line_boxes_preserve_native_bidi_and_wrapped_hit_testing() {
    let context = LayoutContext::new().unwrap();
    let mut req = crate::text::TextRequest::new(
        "Office 登录 365\nעברית 2026 מחברת\n123 عربي\n\n账户与设置 Personal accounts",
    );
    req.scale = 1.75;
    req.width = Some(90.);
    let natural = context
        .layout_styled(&req, LayoutOptions::default())
        .unwrap();
    let options = LayoutOptions {
        line_height: Some(18.5),
        ..Default::default()
    };
    let fixed = context.layout_styled(&req, options).unwrap();
    let lines = fixed.line_metrics();
    assert!(lines.len() > req.text.lines().count());
    assert_eq!(natural.line_metrics().len(), lines.len());
    for (i, line) in natural.line_metrics().iter().enumerate() {
        let y = line[1] + line[3] / 2.;
        let row = i as f64 * 18.5;
        assert_eq!(fixed.line_range_at(row), natural.line_range_at(y));
        for x in [0., 12., 45., 89.] {
            let expected = natural.hit_test(x, y);
            assert_eq!(fixed.hit_test(x, row + 0.01), expected);
            assert_eq!(fixed.hit_test(x, row + 18.49), expected);
        }
    }
    // A rich span with a different height still needs Pango's per-run metrics.
    let tall = LayoutSpan {
        range: 0..6,
        size: 18.,
        weight: 400,
        italic: false,
        line_height: Some(42.),
        color: [0, 0, 0, 255],
    };
    let normal = LayoutSpan {
        line_height: None,
        ..tall.clone()
    };
    let mixed = context
        .layout_rich(&req, options, std::slice::from_ref(&tall))
        .unwrap();
    assert!(mixed.line_metrics()[0][3] >= 42.);
    let overridden = context.layout_rich(&req, options, &[tall, normal]).unwrap();
    assert!(overridden.line_metrics().iter().all(|line| line[3] == 18.5));
}
