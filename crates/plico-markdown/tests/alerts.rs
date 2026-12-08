use plico_markdown::{AlertKind, BlockKind, Document, Stream};
use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, PaintCommand, Point,
    PointerButton, PointerEvent, PointerPhase, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};
use std::time::Duration;

#[test]
fn only_top_level_quotes_with_a_recognized_marker_and_body_become_alerts() {
    for (name, kind) in [
        ("note", AlertKind::Note),
        ("TIP", AlertKind::Tip),
        ("Important", AlertKind::Important),
        ("WARNING", AlertKind::Warning),
        ("CAUTION", AlertKind::Caution),
    ] {
        let mut doc = Document::default();
        doc.update(
            &format!(">\r\n>  [!{name}]   \r\n> **Body**\r\n"),
            Duration::ZERO,
        );
        let quote = &doc.blocks()[0];
        assert_eq!(quote.alert_kind(), Some(kind));
        assert_eq!(quote.children[0].text, "Body");
        assert!(!quote.children[0].spans.is_empty());
    }

    for source in [
        "> [!NOTE]",
        "> [!TIP] more\n> Body",
        "> [!UNKNOWN]\n> Body",
        "> First\n> [!NOTE]\n> Body",
        "> > [!NOTE]\n> > Body",
        "- first\n\n  > [!NOTE]\n  > Body",
        "> [!NOTE]\n>\n> [ref]: /docs",
    ] {
        fn verify(blocks: &[plico_markdown::Block]) {
            for block in blocks {
                assert_eq!(block.alert_kind(), None);
                verify(&block.children);
            }
        }
        let mut doc = Document::default();
        doc.update(source, Duration::ZERO);
        verify(doc.blocks());
    }

    let mut doc = Document::default();
    doc.update("> [!WARNING]\n>\n> - one\n> - two", Duration::ZERO);
    assert_eq!(doc.blocks()[0].children[0].kind, BlockKind::List);
    doc.update("> [!NOTE]\nlazy line.", Duration::ZERO);
    assert_eq!(doc.blocks()[0].children[0].text, "lazy line.");
}

struct Preview {
    stream: Stream,
    theme: Theme,
}

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.stream.show(ui);
    }

    fn theme(&self) -> Theme {
        self.theme
    }
}

fn preview(input: &str, finished: bool) -> TreeTester<Preview> {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(input);
    if finished {
        stream.finish();
    }
    TreeTester::with_viewport(
        Preview {
            stream,
            theme: Theme::default(),
        },
        Size::new(500., 350.),
    )
}

fn has_text(ui: &TreeTester<Preview>, text: &str) -> bool {
    ui.text_bounds(text).is_some()
}

#[test]
fn streamed_marker_previews_alert_until_body_arrives_or_stream_finishes() {
    let mut ui = preview("> [!CAUT", false);
    assert!(!has_text(&ui, "Caution"));
    ui.source.update(|view| view.stream.push("ION]"));
    ui.frame();
    assert!(has_text(&ui, "Caution"));
    assert!(!has_text(&ui, "[!CAUTION]"));
    ui.source.update(|view| view.stream.finish());
    ui.frame();
    assert!(!has_text(&ui, "Caution"));
    assert!(has_text(&ui, "[!CAUTION]"));

    let mut ui = preview("> [!WARNING]", false);
    ui.source
        .update(|view| view.stream.push("\n> Watch the **gap**."));
    ui.frame();
    assert!(has_text(&ui, "Warning"));
    assert!(has_text(&ui, "Watch the gap."));
    assert!(!has_text(&ui, "[!WARNING]"));
}

#[test]
fn alert_copy_keeps_its_semantics_and_omits_the_generated_title_from_plain_text() {
    let input = "> [!NOTE]\n>\n> Save **first**.\n\n> [!TIP]\n> - Continue\n\nTail.";
    let mut ui = preview(input, true);
    let rect = ui.text_caret("Save first.", 2).unwrap();
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        ui.source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point {
                x: rect.x0 + 0.1,
                y: rect.center().y,
            },
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
    }
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    ui.source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "a",
        primary,
    )));
    let response = ui.source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "c",
        primary,
    )));
    let Some(ClipboardRequest::WriteContent(data)) = response.clipboard else {
        panic!("expected rich alert clipboard formats");
    };
    assert_eq!(data.formats["text/markdown"], input.as_bytes());
    assert_eq!(
        data.text.as_deref(),
        Some("Save first.\n\nContinue\n\nTail.")
    );
    let html = data.html.unwrap();
    assert!(html.contains("class=\"markdown-alert markdown-alert-note\""));
    assert!(html.contains("class=\"markdown-alert markdown-alert-tip\""));
    assert!(
        html.contains(
            "<p class=\"markdown-alert-title\">Note</p>\n<p>Save <strong>first</strong>.</p>"
        ),
        "{html}"
    );
    assert!(
        html.contains("<p class=\"markdown-alert-title\">Tip</p>\n<ul>\n<li>Continue</li>"),
        "{html}"
    );
}

fn icon_tinted(group: &plico_renderer::svg::usvg::Group, expected: u32) -> bool {
    use plico_renderer::svg::usvg::{Node, Paint};
    let matches = |paint: &Paint| {
        matches!(paint, Paint::Color(color)
        if u32::from_be_bytes([0, color.red, color.green, color.blue]) == expected)
    };
    group.children().iter().any(|node| match node {
        Node::Group(group) => icon_tinted(group, expected),
        Node::Path(path) => {
            path.stroke().is_some_and(|stroke| matches(stroke.paint()))
                || path.fill().is_some_and(|fill| matches(fill.paint()))
        }
        _ => false,
    })
}

#[test]
fn five_alerts_color_the_marker_and_title_in_both_themes() {
    let input = concat!(
        "> [!NOTE]\n> Body.\n\n",
        "> [!TIP]\n> Body.\n\n",
        "> [!IMPORTANT]\n> Body.\n\n",
        "> [!WARNING]\n> Body.\n\n",
        "> [!CAUTION]\n> Body.\n",
    );
    for (theme, colors) in [
        (
            plico::Theme::default(),
            [0x0969da, 0x1a7f37, 0x8250df, 0x9a6700, 0xd1242f],
        ),
        (
            plico::Theme::dark(),
            [0x4493f8, 0x3fb950, 0xab7df8, 0xd29922, 0xf85149],
        ),
    ] {
        let mut ui = preview(input, true);
        ui.source.update(|view| view.theme = theme);
        ui.frame();
        let scene = ui.scene.flattened();
        for (name, color) in ["Note", "Tip", "Important", "Warning", "Caution"]
            .into_iter()
            .zip(colors)
        {
            assert!(has_text(&ui, name));
            let brush = plico_tree::style::resolve_color(&theme, Color::Literal(color)).into();
            let glyphs = scene.commands.iter().filter(|command| {
                matches!(command, PaintCommand::GlyphRun { brush: actual, .. } if *actual == brush)
            }).count();
            let shapes = scene.commands.iter().filter(|command| {
                matches!(command, PaintCommand::Fill { brush: actual, .. } | PaintCommand::Stroke { brush: actual, .. } if *actual == brush)
            }).count();
            let icon = scene.commands.iter().any(|command| {
                matches!(command,
                PaintCommand::Svg { document, .. } if icon_tinted(document.0.root(), color))
            });
            assert!(
                icon && glyphs > 0 && shapes > 0,
                "{name}: {glyphs} glyph runs, {shapes} shapes"
            );
        }
    }
}
