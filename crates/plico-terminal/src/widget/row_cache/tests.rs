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
#[ignore = "manual CPU paint benchmark"]
fn benchmark_scrolling_rows() {
    let mut widget = TerminalWidget::headless(100, 48);
    widget.set_font_metrics(8.0, 17.5);
    let colors = TermColors::default();
    let lines: Vec<_> = (0..400)
        .map(|index| format!("\x1b[36m{index:04}\x1b[0m  compiling plico-terminal: processing terminal scroll output\r\n"))
        .collect();

    for use_cache in [false, true, true, false] {
        let mut text = TextContext::new();
        let mut cache = RowPaintCache::default();
        let mut elapsed = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            widget.feed(line.as_bytes());
            snapshot(&mut widget);
            let start = Instant::now();
            let scene = paint_rows(
                &mut widget,
                &mut text,
                use_cache.then_some(&mut cache),
                None,
                &colors,
                2.0,
            );
            // The desktop scene builder currently flattens widget fragments.
            let mut desktop_scene = Scene::new();
            desktop_scene.append_scene(scene, Affine::IDENTITY);
            std::hint::black_box(desktop_scene);
            if index >= 100 {
                elapsed.push(start.elapsed());
            }
        }
        elapsed.sort_unstable();
        eprintln!(
            "cached={use_cache} p50={:?} p95={:?}",
            elapsed[elapsed.len() / 2],
            elapsed[elapsed.len() * 95 / 100],
        );
    }
}

#[test]
#[ignore = "manual CPU paint benchmark"]
fn profile_terminal_row_updates() {
    let colors = TermColors::default();
    let line =
        "\x1b[36mcompiling plico-terminal\x1b[0m: processing terminal output 0123456789 abcdef";
    for name in ["cursor", "edit", "scroll"] {
        let mut widget = TerminalWidget::headless(100, 48);
        widget.set_font_metrics(8.0, 17.5);
        let mut text = TextContext::new();
        let mut cache = RowPaintCache::default();
        for index in 0..48 {
            widget.feed(format!("{index:02} {line}\r\n").as_bytes());
        }
        let mut samples = Vec::with_capacity(300);
        for index in 0..340 {
            match name {
                "cursor" => widget.feed(if index % 2 == 0 {
                    b"\x1b[1;1H"
                } else {
                    b"\x1b[2;1H"
                }),
                "edit" => widget.feed(format!("\x1b[2;1H{index:03} {line}").as_bytes()),
                _ => widget.feed(format!("\x1b[48;1H{index:03} {line}\r\n").as_bytes()),
            };
            snapshot(&mut widget);
            let start = Instant::now();
            let scene = paint_rows(&mut widget, &mut text, Some(&mut cache), None, &colors, 2.0);
            let mut desktop = Scene::new();
            desktop.append_scene(scene, Affine::IDENTITY);
            std::hint::black_box(desktop);
            if index >= 40 {
                samples.push(start.elapsed());
            }
        }
        samples.sort_unstable();
        eprintln!("{name} p50={:?} p95={:?}", samples[150], samples[285]);
    }
}

#[test]
#[ignore = "manual CPU paint benchmark"]
fn profile_terminal_scene_expansion() {
    use plico_renderer::paint::prepared::PreparedCommands;

    let colors = TermColors::default();
    let mut widget = TerminalWidget::headless(100, 48);
    widget.set_font_metrics(8.0, 17.5);
    let mut text = TextContext::new();
    let mut cache = RowPaintCache::default();
    let line =
        "\x1b[36mcompiling plico-terminal\x1b[0m: processing terminal output 0123456789 abcdef";
    for index in 0..48 {
        widget.feed(format!("{index:02} {line}\r\n").as_bytes());
    }
    let mut recording = Vec::with_capacity(300);
    let mut expansion = Vec::with_capacity(300);
    let mut commands = 0;
    for index in 0..340 {
        widget.feed(format!("\x1b[48;1H{index:03} {line}\r\n").as_bytes());
        snapshot(&mut widget);
        let start = Instant::now();
        let scene = paint_rows(&mut widget, &mut text, Some(&mut cache), None, &colors, 2.0);
        let mut desktop = Scene::new();
        desktop.append_cached_scene(scene, Affine::scale(2.0));
        let recorded = start.elapsed();
        let start = Instant::now();
        let prepared = PreparedCommands::expand_for_replay(&desktop, None, true);
        let expanded = start.elapsed();
        commands = std::hint::black_box(prepared).len();
        if index >= 40 {
            recording.push(recorded);
            expansion.push(expanded);
        }
    }
    for (label, mut values) in [("record", recording), ("expand", expansion)] {
        values.sort_unstable();
        eprintln!(
            "{label} ({commands} commands) p50={:?} p95={:?}",
            values[150], values[285]
        );
    }
}

#[test]
#[ignore = "manual CPU paint benchmark"]
fn profile_terminal_repaint_columns() {
    let colors = TermColors::default();
    for (name, content) in [
        ("short rows", "\x1b[36mjob\x1b[0m ready".to_owned()),
        ("dense rows", "compile ".repeat(12)),
    ] {
        let mut widget = TerminalWidget::headless(100, 48);
        widget.set_font_metrics(8.0, 17.5);
        let mut text = TextContext::new();
        for row in 0..48 {
            if row != 0 {
                widget.feed(b"\r\n");
            }
            widget.feed(content.as_bytes());
        }
        snapshot(&mut widget);
        let mut samples = Vec::with_capacity(160);
        let mut commands = 0;
        for frame in 0..180 {
            let start = Instant::now();
            let scene = paint_rows(&mut widget, &mut text, None, None, &colors, 2.0);
            let elapsed = start.elapsed();
            commands = std::hint::black_box(scene).commands.len();
            if frame >= 20 {
                samples.push(elapsed);
            }
        }
        samples.sort_unstable();
        eprintln!(
            "{name} ({commands} commands) p50={:?} p95={:?}",
            samples[80], samples[152]
        );
    }
}
