use super::*;

#[test]
fn edit_keeps_matching_layouts_and_updates_offsets_and_styles() {
    let mut lines = VisibleLines::default();
    let mut text = TextContext::new();
    let family = Arc::from("monospace");
    let before = Buffer::new("first\nsecond\nthird\n");
    let after = Buffer::new("long first\nsecond\nthird\n");

    lines.refresh(&mut text, &before, 0..3, &[], &[], &family);
    let old_layouts: Vec<_> = lines.iter().map(|line| line.layout.clone()).collect();
    let old_gutter = lines.lines[0].number_layout.clone();

    let mut styles: Vec<Arc<[TextRun]>> = vec![Arc::from([]); 3];
    styles[2] = Arc::from([TextRun {
        range: 0..5,
        font_size: FONT,
        font_weight: 700.,
        font_italic: false,
        line_height: Some((LINE, false)),
        strikethrough: false,
        color: [255, 255, 255, 255],
    }]);
    lines.refresh(&mut text, &after, 0..3, &styles, &[], &family);
    assert!(!Arc::ptr_eq(&old_layouts[0], &lines.lines[0].layout));
    assert!(Arc::ptr_eq(&old_gutter, &lines.lines[0].number_layout));
    assert!(Arc::ptr_eq(&old_layouts[1], &lines.lines[1].layout));
    assert_eq!(lines.lines[1].start, 11);
    assert!(!Arc::ptr_eq(&old_layouts[2], &lines.lines[2].layout));

    let second = lines.lines[1].layout.clone();
    lines.refresh(&mut text, &after, 1..3, &styles, &[], &family);
    assert!(Arc::ptr_eq(&second, &lines.lines[0].layout));
    text.clear_caches();
    assert!(!lines.matches(&text, 2));
    lines.refresh(&mut text, &after, 1..3, &styles, &[], &family);
    assert!(!Arc::ptr_eq(&second, &lines.lines[0].layout));
}

#[test]
fn semantic_ranges_crossing_lines_split_only_the_covered_syntax() {
    let syntax = Arc::<[TextRun]>::from([TextRun {
        range: 0..8,
        font_size: FONT,
        font_weight: 400.,
        font_italic: false,
        line_height: None,
        strikethrough: false,
        color: [1; 4],
    }]);
    let tokens = [
        crate::SemanticToken {
            range: 2..7,
            color: [2; 4],
        },
        crate::SemanticToken {
            range: 9..11,
            color: [3; 4],
        },
    ];
    let result = overlay(&syntax, &tokens, 5, 13);
    assert_eq!(
        result
            .iter()
            .map(|r| (r.range.clone(), r.color[0]))
            .collect::<Vec<_>>(),
        [(0..2, 2), (2..4, 1), (4..6, 3), (6..8, 1)]
    );
    assert!(Arc::ptr_eq(&syntax, &overlay(&syntax, &tokens, 15, 23)));
}
