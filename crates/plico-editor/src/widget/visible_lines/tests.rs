use super::*;

#[test]
fn edit_keeps_matching_layouts_and_updates_offsets_and_styles() {
    let mut lines = VisibleLines::default();
    let mut text = TextContext::new();
    let family = Arc::from("monospace");
    let before = Buffer::new("first\nsecond\nthird\n");
    let after = Buffer::new("long first\nsecond\nthird\n");

    lines.refresh(&mut text, &before, 0..3, &[], &family);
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
    lines.refresh(&mut text, &after, 0..3, &styles, &family);
    assert!(!Arc::ptr_eq(&old_layouts[0], &lines.lines[0].layout));
    assert!(Arc::ptr_eq(&old_gutter, &lines.lines[0].number_layout));
    assert!(Arc::ptr_eq(&old_layouts[1], &lines.lines[1].layout));
    assert_eq!(lines.lines[1].start, 11);
    assert!(!Arc::ptr_eq(&old_layouts[2], &lines.lines[2].layout));

    let second = lines.lines[1].layout.clone();
    lines.refresh(&mut text, &after, 1..3, &styles, &family);
    assert!(Arc::ptr_eq(&second, &lines.lines[0].layout));
    text.clear_caches();
    assert!(!lines.matches(&text, 2));
    lines.refresh(&mut text, &after, 1..3, &styles, &family);
    assert!(!Arc::ptr_eq(&second, &lines.lines[0].layout));
}

#[test]
#[ignore = "manual CPU layout benchmark"]
fn benchmark_editor_single_line_edit() {
    const ROWS: usize = 80;
    let base = (0..ROWS)
        .map(|number| format!("let output_{number} = format!(\"rendered line {number}\");\n"))
        .collect::<String>();
    let edited = base.replacen("output_0", "output_00", 1);
    let buffers = [Buffer::new(base.as_str()), Buffer::new(edited.as_str())];
    let family = Arc::from("monospace");
    for retain in [false, true, true, false] {
        let mut elapsed = Vec::new();
        let mut lines = VisibleLines::default();
        let mut text = TextContext::new();
        for index in 0..400 {
            let start = std::time::Instant::now();
            if !retain {
                lines.lines.clear();
            }
            lines.refresh(&mut text, &buffers[index % 2], 0..ROWS, &[], &family);
            std::hint::black_box(&lines);
            if index >= 100 {
                elapsed.push(start.elapsed());
            }
        }
        elapsed.sort_unstable();
        eprintln!(
            "retained={retain} p50={:?} p95={:?}",
            elapsed[elapsed.len() / 2],
            elapsed[elapsed.len() * 95 / 100],
        );
    }
}
