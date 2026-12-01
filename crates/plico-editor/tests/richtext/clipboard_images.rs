use plico::{KeyEvent, KeyPhase, Modifiers};
use plico_editor::richtext::{Document, RichTextEditor, Text};
use plico_renderer::{
    PaintCommand, UiEvent, Widget, WidgetGeometry, WidgetHarness, WidgetRasterImage,
};

fn key(key: &str, modifiers: Modifiers) -> UiEvent {
    UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, modifiers))
}

fn harness(document: Document, size: [f32; 2]) -> WidgetHarness<RichTextEditor> {
    let mut view = WidgetHarness::new(RichTextEditor::new(document));
    view.layout(WidgetGeometry {
        content_size: size,
        ..Default::default()
    });
    view.widget_mut().focus_changed(true);
    view
}
use plico_renderer::platform::{
    ClipboardContent, ClipboardImage, EffectCompletion, EffectPayload, EffectResult,
};

fn primary() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    }
}

fn paste(view: &mut WidgetHarness<RichTextEditor>, content: ClipboardContent) {
    view.event(&key("v", primary()));
    let request = view.widget_mut().take_effect().unwrap();
    view.widget_mut().complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ClipboardContent(content),
    });
}

fn copy(view: &mut WidgetHarness<RichTextEditor>) -> ClipboardContent {
    view.event(&key("a", primary()));
    view.event(&key("c", primary()));
    let EffectPayload::ClipboardWriteContent(content) =
        view.widget_mut().take_effect().unwrap().payload
    else {
        panic!("expected rich copy");
    };
    content
}

fn pixels(view: &mut WidgetHarness<RichTextEditor>) -> Vec<[u8; 4]> {
    view.paint()
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Fill {
                brush: peniko::Brush::Image(brush),
                ..
            } => Some(brush.image.data.as_ref()[..4].try_into().unwrap()),
            _ => None,
        })
        .collect()
}

#[test]
fn rich_copy_keeps_attachment_pixels_across_editors_with_colliding_urls() {
    let red = [255, 0, 0, 255];
    let blue = [0, 0, 255, 255];
    let source = Document::new(Text::from_html("<b>label</b>"));
    source.set_selection(5, 5);
    let mut first = harness(source.clone(), [320., 120.]);
    paste(
        &mut first,
        ClipboardContent {
            image: Some(ClipboardImage {
                width: 1,
                height: 1,
                rgba: red.to_vec(),
            }),
            ..Default::default()
        },
    );
    assert_eq!(pixels(&mut first), [red]);
    let content = copy(&mut first);
    let mut attachment = source
        .text()
        .paragraphs()
        .next()
        .unwrap()
        .runs
        .iter()
        .find_map(|run| run.attributes.attachment.clone())
        .unwrap();
    let target = Document::default();
    attachment.name = "Existing".into();
    attachment.image = None;
    let url = attachment.url.clone();
    target.insert_attachment(attachment);
    let mut second = harness(target.clone(), [320., 120.]);
    second.widget_mut().set_attachment_image(
        url,
        WidgetRasterImage::from_rgba8(1, 1, blue.to_vec()).unwrap(),
    );
    assert_eq!(pixels(&mut second), [blue]);
    drop(first);
    drop(source);
    let mut foreign = content.clone();
    let local = "application/x-plico-rich-text-local-copy";
    foreign.formats.remove(local);
    let mut unrelated = harness(Document::default(), [320., 120.]);
    paste(&mut unrelated, foreign);
    assert!(pixels(&mut unrelated).is_empty());
    paste(&mut second, content);
    assert_eq!(target.text().plain_text(), "ExistinglabelClipboard image");
    assert_eq!(pixels(&mut second), [blue, red]);
    assert!(target.undo());
    assert_eq!(pixels(&mut second), [blue]);
    assert!(target.redo());
    assert_eq!(pixels(&mut second), [blue, red]);

    // One URL resolves to different pixels for these two runs. A second
    // generation of copy must preserve both, including the registered image.
    let duplicate = copy(&mut second);
    let mut third = harness(Document::default(), [320., 120.]);
    paste(&mut third, duplicate);
    assert_eq!(pixels(&mut third), [blue, red]);
}
