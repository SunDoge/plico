use plico::prelude::*;
use plico_markdown::{AlertKind, BlockKind, Document, Stream};
use plico_renderer::{
    ClipboardRequest, FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton,
    PointerEvent, PointerPhase, TextContext, UiEvent, scene::layout_node_paragraph,
};
use plico_runtime::{HostView, Source};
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

struct Preview(Stream);
impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.0.show(cx);
    }
}

fn preview(input: &str, finished: bool) -> (Source<Preview>, TextContext) {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(input);
    if finished {
        stream.finish();
    }
    let mut source = Source::new(Preview(stream));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 500, 350);
    (source, text)
}

fn has_text(source: &Source<Preview>, text: &str) -> bool {
    source
        .placed_nodes()
        .iter()
        .any(|node| node.paint.text.as_deref() == Some(text))
}

#[test]
fn streamed_marker_previews_alert_until_body_arrives_or_stream_finishes() {
    let (mut source, mut text) = preview("> [!CAUT", false);
    assert!(!has_text(&source, "Caution"));
    source.update(|view| view.0.push("ION]"));
    source.build_frame(&mut text, 500, 350);
    assert!(has_text(&source, "Caution"));
    assert!(!has_text(&source, "[!CAUTION]"));
    source.update(|view| view.0.finish());
    source.build_frame(&mut text, 500, 350);
    assert!(!has_text(&source, "Caution"));
    assert!(has_text(&source, "[!CAUTION]"));

    let (mut source, mut text) = preview("> [!WARNING]", false);
    source.update(|view| view.0.push("\n> Watch the **gap**."));
    source.build_frame(&mut text, 500, 350);
    assert!(has_text(&source, "Warning"));
    assert!(has_text(&source, "Watch the gap."));
    assert!(!has_text(&source, "[!WARNING]"));
}

#[test]
fn alert_copy_keeps_its_semantics_and_omits_the_generated_title_from_plain_text() {
    let input = "> [!NOTE]\n>\n> Save **first**.\n\n> [!TIP]\n> - Continue\n\nTail.";
    let (mut source, mut text) = preview(input, true);
    let paragraph = source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some("Save first."))
        .unwrap();
    let origin = paragraph.content_origin;
    let rect = layout_node_paragraph(&mut text, paragraph)
        .unwrap()
        .caret_rect(2)
        .unwrap();
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point {
                x: f64::from(origin[0] + rect[0]) + 0.1,
                y: f64::from(origin[1] + (rect[1] + rect[3]) / 2.),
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
    source.handle_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "a",
        primary,
    )));
    let response = source.handle_event(UiEvent::Key(KeyEvent::logical(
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
        let mut stream = Stream::default();
        stream.reduced_motion = true;
        stream.push(input);
        stream.finish();
        let mut engine = plico::Engine::default();
        engine.set_theme(theme);
        engine.frame_declarations(|cx| stream.show(cx)).unwrap();
        let snapshot = engine.snapshot();
        assert_eq!(snapshot[0].children.len(), 5);
        for ((block, name), color) in snapshot[0]
            .children
            .iter()
            .zip(["Note", "Tip", "Important", "Warning", "Caution"])
            .zip(colors)
        {
            let color = Color::Literal(color);
            assert_eq!(block.children[0].style.background, Some(color));
            let title = &block.children[1].children[0];
            assert_eq!(title.children[0].kind, plico::Kind::Svg);
            assert_eq!(title.children[0].style.foreground, color);
            assert_eq!(title.children[1].text, name);
            assert_eq!(title.children[1].style.foreground, color);
        }
    }
}
