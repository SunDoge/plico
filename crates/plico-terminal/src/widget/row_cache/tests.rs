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
    widget: &TerminalWidget,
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
    let before = paint_rows(&widget, &mut text, Some(&mut cache), None, &colors, scale);

    widget.feed(b"\r\nnext");
    snapshot(&mut widget);
    let after = paint_rows(&widget, &mut text, Some(&mut cache), None, &colors, scale);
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
            &widget,
            &mut text,
            Some(&mut cache),
            selection,
            &colors,
            scale,
        );
        let reference = paint_rows(&widget, &mut text, None, selection, &colors, scale);
        assert_eq!(cached.flattened(), reference);
    }

    text.clear_caches();
    let refreshed = paint_rows(&widget, &mut text, Some(&mut cache), None, &colors, scale);
    assert!(!fragment(&refreshed, 0).shares_commands_with(fragment(&after, 0)));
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
                &widget,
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
