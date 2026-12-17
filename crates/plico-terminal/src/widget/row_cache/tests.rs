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
            widget.draw_row(&mut cx, selection, 0, row);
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
    let fill_count = |scene: Scene| {
        scene
            .commands
            .iter()
            .filter(|command| matches!(command, PaintCommand::Fill { .. }))
            .count()
    };
    assert_eq!(
        fill_count(paint_rows(&mut widget, &mut text, None, None, &colors, 1.0)),
        1
    );
    let selection = SelectionRange::new(
        Pos::new(Line(0), Column(5)),
        Pos::new(Line(0), Column(6)),
        false,
    );
    assert_eq!(
        fill_count(paint_rows(
            &mut widget,
            &mut text,
            None,
            Some(selection),
            &colors,
            1.0
        )),
        3,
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
