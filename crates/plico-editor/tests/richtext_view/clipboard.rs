use super::*;

#[test]
fn hosted_rich_clipboard_dispatch_preserves_html_and_rejects_stale_paste() {
    use plico_renderer::platform::{ClipboardContent, EffectPayload, EffectResult};

    let doc = Document::new(Text::new("alpha").format(0..5, |a| a.weight = 700));
    doc.set_selection(0, 5);
    let mut host = host(RichTextEditor::new(doc.clone()));
    let mut frames = EditorFrames::new(&mut host, 260);
    frames.draw(&mut host);
    focus_note(&mut host);
    let primary = Modifiers::PRIMARY;
    assert!(host.handle_event(key("c", primary)).handled);
    let request = host.take_effect().unwrap();
    let EffectPayload::ClipboardWriteContent(content) = request.payload else {
        panic!("expected a clipboard write")
    };
    assert_eq!(content.text.as_deref(), Some("alpha"));
    assert!(content.html.unwrap().contains("<strong>"));
    assert_eq!(content.formats["text/markdown"], b"**alpha**");

    let complete_paste = |host: &mut TreeSource<Host>, modifiers, stale| {
        assert!(host.handle_event(key("v", modifiers)).handled);
        let request = host.take_effect().unwrap();
        if modifiers.contains(Modifiers::SHIFT) {
            assert_eq!(request.payload, EffectPayload::ClipboardReadContent);
        } else {
            assert_eq!(
                request.payload,
                EffectPayload::ClipboardReadFormats {
                    formats: vec![
                        "application/x-plico-rich-text".into(),
                        "text/rtf".into(),
                        "text/markdown".into(),
                        "application/x-plico-rich-text-local-copy".into()
                    ],
                }
            );
        }
        if stale {
            doc.set_selection(0, 0);
        }
        host.complete_effect(
            request.reply(EffectResult::ClipboardContent(ClipboardContent {
                html: Some("<p><em>乙</em></p>".into()),
                text: Some("乙".into()),
                ..ClipboardContent::default()
            })),
        );
    };

    complete_paste(&mut host, primary, true);
    assert_eq!(doc.text().to_string(), "alpha");
    doc.set_selection(0, 5);
    complete_paste(&mut host, primary, false);
    assert_eq!(doc.text().to_string(), "乙");
    assert!(doc.text().attributes_at(0).italic);
    assert!(doc.undo());
    doc.set_selection(0, 5);
    complete_paste(&mut host, primary | Modifiers::SHIFT, false);
    assert_eq!(doc.text().to_string(), "乙");
    assert!(doc.text().attributes_at(0).bold());
    assert!(!doc.text().attributes_at(0).italic);
}

#[test]
fn image_only_clipboard_paste_mounts_a_local_attachment() {
    use plico_renderer::platform::{ClipboardContent, ClipboardImage, EffectResult};

    let doc = Document::default();
    let mut view = harness(doc.clone(), [320., 120.]);
    let primary = Modifiers::PRIMARY;
    view.event(&key("v", primary));
    let request = view.widget_mut().take_effect().unwrap();
    view.widget_mut()
        .complete_effect(
            request.reply(EffectResult::ClipboardContent(ClipboardContent {
                image: Some(ClipboardImage {
                    width: 4,
                    height: 4,
                    rgba: vec![255; 64],
                }),
                ..ClipboardContent::default()
            })),
        );
    assert_eq!(doc.text().len(), 1);
    assert_eq!(doc.text().plain_text(), "Clipboard image");
    let scene = view.paint().flattened();
    assert!(scene.commands.iter().any(|command| matches!(
        command,
        PaintCommand::Fill {
            brush: peniko::Brush::Image(_),
            ..
        }
    )));
}

#[test]
fn native_rtf_and_markdown_clipboard_formats_have_ordered_fallbacks() {
    use plico_renderer::platform::{ClipboardContent, EffectResult};

    let mut paragraph = Paragraph {
        runs: vec![Run::new(
            "rich",
            Attributes {
                tag: "citation".into(),
                weight: 650,
                link: "javascript:alert(1)".into(),
                ..Attributes::default()
            },
        )],
        ..Paragraph::default()
    };
    paragraph.style.id = "from-source".into();
    let private = serde_json::to_vec(&[paragraph]).unwrap();
    let rich = "application/x-plico-rich-text";
    let rtf = ("text/rtf", br"{\rtf1\ansi\b rtf}".as_slice());
    let truncated = ("text/rtf", br"{\rtf1\b truncated".as_slice());
    let md = ("text/markdown", b"**md**".as_slice());
    let html = Some("<i>html</i>");
    let empty_html = Some("<p></p>");
    let doc = Document::default();
    let mut view = harness(doc.clone(), [320., 120.]);
    let primary = Modifiers::PRIMARY;

    for (formats, html, expected, modifiers) in [
        (
            vec![(rich, private.as_slice()), rtf, md],
            html,
            "rich",
            primary,
        ),
        (vec![(rich, b"invalid"), rtf, md], html, "html", primary),
        (vec![rtf, md], empty_html, "rtf", primary),
        (vec![truncated, md], empty_html, "md", primary),
        (vec![("text/markdown", &[0xff])], None, "plain", primary),
        (vec![rtf, md], html, "plain", primary | Modifiers::SHIFT),
    ] {
        doc.set_text(Text::default());
        view.event(&key("v", modifiers));
        let request = view.widget_mut().take_effect().unwrap();
        view.widget_mut().complete_effect(
            request.reply(EffectResult::ClipboardContent(ClipboardContent {
                html: html.map(str::to_owned),
                text: Some("plain".into()),
                formats: formats
                    .into_iter()
                    .map(|(mime, data)| (mime.to_owned(), data.to_vec()))
                    .collect(),
                ..ClipboardContent::default()
            })),
        );
        let text = doc.text();
        assert_eq!(text.to_string(), expected);
        assert!(text.paragraph(0).unwrap().style.id.is_empty());
        let attr = text.attributes_at(0);
        assert_eq!(attr.italic, expected == "html");
        assert_eq!(attr.bold(), matches!(expected, "rich" | "rtf" | "md"));
        if expected == "rich" {
            assert_eq!(attr.tag, "citation");
            assert_eq!(attr.weight, 650);
            assert!(attr.link.is_empty());
        }
    }
}
