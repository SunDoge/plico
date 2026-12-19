use super::*;
use plico_renderer::PaintCommand;

fn snapshot(widget: &mut TerminalWidget) {
    let mut terminal = widget.terminal.lock();
    let damage = terminal.peek_damage_event().unwrap_or(TerminalDamage::Noop);
    terminal.snapshot_visible(
        &damage,
        &mut widget.visible_rows,
        &mut widget.visible_styles,
        &mut widget.visible_extras,
    );
    let _ = terminal.damage();
    terminal.reset_damage();
}

fn paint_rows(
    widget: &mut TerminalWidget,
    text: &mut TextContext,
    cache: Option<&mut RowPaintCache>,
    selection: Option<SelectionRange>,
    colors: &TermColors,
    scale: f64,
) -> Scene {
    let mut scene = Scene::new();
    let mut cx = RowPaintContext {
        span: None,
        scene: &mut scene,
        text,
        colors,
        default_background: terminal_ansi_color(
            AnsiColor::Named(NamedColor::Background),
            false,
            colors,
            widget.theme_foreground,
            widget.theme_background,
        ),
        device_scale: scale,
    };
    if let Some(cache) = cache {
        cache.draw_rows(widget, &mut cx, selection, 0);
    } else {
        for row in 0..widget.visible_rows.len() {
            widget.draw_row(&mut cx, &mut RowInk::default(), selection, 0, row);
        }
    }
    scene
}

fn fragment(scene: &Scene, index: usize) -> &Scene {
    let PaintCommand::Fragment { scene, .. } = &scene.commands[index] else {
        panic!("expected a retained row");
    };
    scene
}

#[test]
fn scrolling_keeps_rows_and_respects_fractional_cell_geometry() {
    let mut widget = TerminalWidget::headless(28, 4);
    widget.set_font_metrics(8.25, 17.5);
    let mut text = TextContext::new();
    let mut cache = RowPaintCache::default();
    let colors = TermColors::default();
    let scale = 1.25;
    widget.feed("first\r\n\x1b[1;32mCafe\u{301}\x1b[0m\r\n\x1b[41m█┘你\x1b[0m\r\n Café".as_bytes());
    snapshot(&mut widget);
    let before = paint_rows(
        &mut widget,
        &mut text,
        Some(&mut cache),
        None,
        &colors,
        scale,
    );

    widget.feed(b"\r\nnext");
    snapshot(&mut widget);
    let after = paint_rows(
        &mut widget,
        &mut text,
        Some(&mut cache),
        None,
        &colors,
        scale,
    );
    assert!(fragment(&after, 0).shares_commands_with(fragment(&before, 1)));
    assert!(!fragment(&after, 1).shares_commands_with(fragment(&before, 2)));
    assert!(fragment(&after, 2).shares_commands_with(fragment(&before, 3)));

    let selection = SelectionRange::new(
        Pos::new(Line(1), Column(3)),
        Pos::new(Line(2), Column(2)),
        false,
    );
    for selection in [None, Some(selection), None] {
        let cached = paint_rows(
            &mut widget,
            &mut text,
            Some(&mut cache),
            selection,
            &colors,
            scale,
        );
        let reference = paint_rows(&mut widget, &mut text, None, selection, &colors, scale);
        assert_eq!(cached.flattened(), reference);
    }

    text.clear_caches();
    let refreshed = paint_rows(
        &mut widget,
        &mut text,
        Some(&mut cache),
        None,
        &colors,
        scale,
    );
    assert!(!fragment(&refreshed, 0).shares_commands_with(fragment(&after, 0)));
}

#[test]
fn cursor_and_snapshot_updates_keep_unchanged_paint_fragments() {
    let mut widget = TerminalWidget::headless(20, 4);
    widget.set_font_metrics(8.0, 18.0);
    let mut text = TextContext::new();
    let mut cache = RowPaintCache::default();
    let colors = TermColors::default();
    widget.feed(b"replace me\r\nsame row\r\nthird row\r\nlast row");
    snapshot(&mut widget);
    for (input, row_changed) in [
        (&b"\x1b[4;1H"[..], false),
        (&b"\x1b[1;1H\x1b[2Ksame row"[..], true),
    ] {
        let before = paint_rows(&mut widget, &mut text, Some(&mut cache), None, &colors, 1.0);
        widget.feed(input);
        // External snapshots also consume Rio's damage. The next paint must
        // still see the dirty row in its shared snapshot storage.
        widget.snapshot_frame(160.0, 72.0, 1.0);
        snapshot(&mut widget);
        assert_eq!(widget.visible_rows[0].dirty, row_changed);
        assert!(widget.visible_rows[1..].iter().all(|row| !row.dirty));
        let after = paint_rows(&mut widget, &mut text, Some(&mut cache), None, &colors, 1.0);
        let reference = paint_rows(&mut widget, &mut text, None, None, &colors, 1.0);
        assert_eq!(after.flattened(), reference);
        for row in 1..4 {
            assert!(fragment(&after, row).shares_commands_with(fragment(&before, row)));
        }
        assert!(
            fragment(&after, 0).shares_commands_with(fragment(&before, usize::from(row_changed)))
        );
    }
}

#[test]
fn matches_the_positions_of_style_runs_among_identical_cells() {
    let mut widget = TerminalWidget::headless(12, 3);
    let mut text = TextContext::new();
    let mut cache = RowPaintCache::default();
    let colors = TermColors::default();
    widget.feed(b"\x1b[31mAA\x1b[0mAAAA\r\nAA\x1b[31mAA\x1b[0mAA");
    snapshot(&mut widget);
    let before = paint_rows(&mut widget, &mut text, Some(&mut cache), None, &colors, 1.0);
    assert!(!fragment(&before, 0).shares_commands_with(fragment(&before, 1)));

    widget.feed(b"\x1b[1;1HAA\x1b[31mAA\x1b[0mAA");
    snapshot(&mut widget);
    let after = paint_rows(&mut widget, &mut text, Some(&mut cache), None, &colors, 1.0);
    let reference = paint_rows(&mut widget, &mut text, None, None, &colors, 1.0);
    assert!(fragment(&after, 0).shares_commands_with(fragment(&before, 1)));
    assert_eq!(after.flattened(), reference);
}

#[test]
fn paints_styled_and_selected_trailing_blanks() {
    let mut widget = TerminalWidget::headless(12, 3);
    let mut text = TextContext::new();
    let colors = TermColors::default();
    widget.feed(b"A\x1b[41m \x1b[0m");
    snapshot(&mut widget);
    widget.set_font_metrics(8.25, 17.5);
    let scale = 1.25;
    let mut spans = |selection| {
        let scene = paint_rows(&mut widget, &mut text, None, selection, &colors, scale);
        scene
            .commands
            .iter()
            .filter_map(|command| match command {
                PaintCommand::Fill { shape, .. } => shape.primitive(),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let cell = |i| cell_fill_rect(i, 0, 8.25, 17.5, scale);
    let rect = plico_renderer::PrimitiveShape::Rect;
    assert_eq!(spans(None), [rect(cell(1))]);
    let selection = SelectionRange::new(
        Pos::new(Line(0), Column(5)),
        Pos::new(Line(0), Column(6)),
        false,
    );
    assert_eq!(
        spans(Some(selection)),
        [rect(cell(1)), rect(cell(5).union(cell(6)))]
    );
}

#[test]
fn batching_keeps_fractional_cell_positions_and_ansi_boundaries() {
    let mut widget = TerminalWidget::headless(20, 1);
    widget.set_font_metrics(8.25, 17.5);
    widget.feed(b"AA A\x1b[31mAA");
    snapshot(&mut widget);
    let scene = paint_rows(
        &mut widget,
        &mut TextContext::new(),
        None,
        None,
        &TermColors::default(),
        1.25,
    );
    let runs: Vec<_> = scene
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            PaintCommand::GlyphRun {
                transform,
                glyphs,
                brush,
                ..
            } => Some((transform, glyphs, brush)),
            _ => None,
        })
        .collect();
    assert_eq!(runs.len(), 2);
    assert_ne!(runs[0].2, runs[1].2);
    assert_eq!(runs[0].1.len(), 3);
    assert_eq!(runs[1].1.len(), 2);
    let dx = runs[0].1[2].x - runs[0].1[0].x;
    assert!((f64::from(dx) * runs[0].0.as_coeffs()[0] - 3. * 8.25).abs() < 0.001);
}

#[test]
fn changed_lines_reuse_shapes_but_not_changed_extras_or_colors() {
    let mut widget = TerminalWidget::headless(40, 2);
    let mut text = TextContext::new();
    let mut cache = RowPaintCache::default();
    let colors = TermColors::default();
    for (content, scale) in [
        ("A\x1b[31mA\x1b[0m你 e\u{301} 1", 1.),
        ("A\x1b[32mA\x1b[0m你 e\u{308} 2", 1.),
        ("A\x1b[1mA\x1b[0m你 e\u{308} 3", 1.75),
    ] {
        widget.feed(format!("\r{content}").as_bytes());
        snapshot(&mut widget);
        let actual = paint_rows(
            &mut widget,
            &mut text,
            Some(&mut cache),
            None,
            &colors,
            scale,
        );
        let reference = paint_rows(&mut widget, &mut text, None, None, &colors, scale);
        assert_eq!(actual.flattened(), reference);
    }
}

#[test]
fn a_repeated_shape_skips_the_builder_and_collisions_only_evict() {
    let mut ink = RowInk::default();
    let key = CellShape {
        character: 'a',
        bold: false,
        color: [255; 4],
    };
    ink.shape(key, || (Arc::new(Scene::new()), 12.));
    assert_eq!(ink.shape(key, || panic!("repeated cell rebuilt")).1, 12.);
    for i in 0..2048 {
        let different = CellShape {
            character: char::from_u32(0x4e00 + i).unwrap(),
            ..key
        };
        assert_eq!(
            ink.shape(different, || (Arc::new(Scene::new()), i as f32))
                .1,
            i as f32
        );
    }
    assert!(ink.cells.len() <= 512);
}

#[test]
fn unchanged_damaged_rows_do_not_rebuild_viewport_index() {
    let mut widget = TerminalWidget::headless(28, 48);
    widget.feed("status: ready\r\n终端".as_bytes());
    let mut text = TextContext::new();
    let mut cache = RowPaintCache::default();
    let colors = TermColors::default();
    snapshot(&mut widget);
    let before = paint_rows(&mut widget, &mut text, Some(&mut cache), None, &colors, 1.);
    let original = cache.rows.clone();
    cache.by_key.shrink_to_fit();
    widget.feed("\x1b[Hstatus: ready\r\n终端".as_bytes());
    snapshot(&mut widget);
    assert!(widget.visible_rows.iter().any(|row| row.dirty));
    let after = paint_rows(&mut widget, &mut text, Some(&mut cache), None, &colors, 1.);
    assert_eq!(cache.by_key.capacity(), 0);
    assert_eq!(before.flattened(), after.flattened());
    assert_eq!(cache.rows.len(), 48);
    assert!(
        original
            .iter()
            .zip(&cache.rows)
            .all(|(a, b)| Arc::ptr_eq(a, b))
    );
}
