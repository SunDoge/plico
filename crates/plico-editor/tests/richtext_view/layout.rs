use super::*;

#[test]
fn virtual_layout_follows_a_far_caret_without_shaping_the_document() {
    let document = Document::new(Text::from_paragraphs((0..50_000).map(|i| Paragraph {
        runs: vec![Run::new(format!("Line {i} — 文"), Attributes::default())],
        ..Paragraph::default()
    })));
    let mut harness = harness(document.clone(), [280., 140.]);
    let last = harness.paint().flattened();
    let visible = harness.widget().visible_paragraphs();
    assert_eq!(visible.end, 50_000);
    assert!(visible.len() < 20);
    assert!(last.commands.len() < 180);
    assert!(harness.widget().ime_state().unwrap().surrounding_text.len() < 4_000);

    document.set_selection(0, 0);
    harness.paint();
    let visible = harness.widget().visible_paragraphs();
    assert_eq!(visible.start, 0);
    assert!(visible.end < 20);
    let first = harness.widget().ime_state().unwrap().cursor_area;
    assert!(first[1] >= 0. && first[3] <= 140.);
}

#[test]
fn inline_images_and_typography_reach_the_scene() {
    let document = Document::new(Text::from_paragraphs([
        Paragraph {
            style: ParagraphStyle {
                heading: 1,
                ..ParagraphStyle::default()
            },
            runs: vec![Run::new("Heading", Attributes::default())],
            ..Paragraph::default()
        },
        Paragraph {
            style: ParagraphStyle {
                list: ListKind::Tasks,
                checked: true,
                ..ParagraphStyle::default()
            },
            runs: vec![Run::new(
                "Inline code",
                Attributes {
                    code: true,
                    ..Attributes::default()
                },
            )],
            ..Paragraph::default()
        },
    ]));
    document.insert_attachment(Attachment {
        image: None,
        width: 25.,
        height: 16.,
        name: "Local image".into(),
        url: "preview".into(),
    });
    let mut harness = harness(document, [400., 200.]);
    harness.widget_mut().set_theme(Theme::dark());
    harness.widget_mut().set_attachment_image(
        "preview",
        WidgetRasterImage::from_rgba8(2, 2, vec![255; 16]).unwrap(),
    );
    let scene = harness.paint().flattened();
    assert!(scene.commands.iter().any(
        |command| matches!(command, PaintCommand::GlyphRun { font_size, .. } if *font_size > 20.)
    ));
    assert!(scene.commands.iter().any(|command| matches!(
        command,
        PaintCommand::Fill {
            brush: peniko::Brush::Image(_),
            ..
        }
    )));
    assert!(
        scene
            .commands
            .iter()
            .any(|command| matches!(command, PaintCommand::Stroke { .. }))
    );
}

#[test]
fn wrapped_paragraph_paints_only_the_visible_inline_images() {
    let document = Document::new(Text::new("wrapped text ".repeat(400)));
    let attachment = Attachment {
        image: Some(std::sync::Arc::new(
            WidgetRasterImage::from_rgba8(2, 2, vec![255; 16]).unwrap(),
        )),
        width: 35.,
        height: 20.,
        name: String::new(),
        url: String::new(),
    };
    let end = document.text().len();
    document.set_selection(end, end);
    document.insert_attachment(Attachment {
        image: Some(std::sync::Arc::new(
            WidgetRasterImage::from_rgba8(3, 2, vec![255; 24]).unwrap(),
        )),
        ..attachment.clone()
    });
    // Force the indexed attachment path, with unloaded objects between the
    // first and last loaded ones.
    for index in (400..4000).step_by(50).rev() {
        document.set_selection(index, index);
        document.insert_attachment(Attachment {
            image: None,
            ..attachment.clone()
        });
    }
    document.set_selection(0, 0);
    document.insert_attachment(attachment);
    document.set_selection(0, 0);
    let mut view = harness(document.clone(), [220., 90.]);
    let image_widths = |scene: Scene| {
        scene
            .flattened()
            .commands
            .iter()
            .filter_map(|command| match command {
                PaintCommand::Fill {
                    brush: peniko::Brush::Image(image),
                    ..
                } => Some(image.image.width),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(image_widths(view.paint()), [2]);
    assert!(view.event(&key("End", Modifiers::CONTROL)).is_handled());
    assert_eq!(image_widths(view.paint()), [3]);
}

#[test]
fn whole_paragraph_selection_only_paints_visible_rows() {
    use plico_renderer::{Point, WheelDeltaMode};

    let document = Document::new(Text::new("Plico עברית e\u{301} ".repeat(500)));
    document.set_selection(0, document.text().len());
    let mut view = harness(document, [240., 100.]);
    let _ = view.paint();
    for delta_y in [-100_000., 800., 2500.] {
        view.event(&UiEvent::scroll(
            Point { x: 40., y: 40. },
            [0., delta_y],
            WheelDeltaMode::Pixel,
        ));
        let fills = view
            .paint()
            .commands
            .iter()
            .filter(|command| matches!(command, PaintCommand::Fill { .. }))
            .count();
        assert!(
            (3..=12).contains(&fills),
            "{fills} fills at scroll delta {delta_y}"
        );
    }
}

#[test]
fn accessible_rich_text_uses_visible_wrapped_lines_and_bidi_geometry() {
    let value = "Hello עולם and more text that wraps. ".repeat(9);
    let document = Document::new(Text::new(value.as_str()));
    let mut view = harness(document, [170., 300.]);
    view.paint();
    let projected = view.widget().accessible_text().unwrap();
    let laid_out = &projected.visible[0].runs;
    assert_eq!(
        laid_out
            .iter()
            .map(|run| run.value.as_str())
            .collect::<String>(),
        value,
    );
    assert!(laid_out.iter().filter(|run| run.ends_line).count() > 1);
    assert!(
        laid_out
            .iter()
            .filter_map(|run| run.geometry.as_ref())
            .any(|geometry| geometry.right_to_left)
    );
    let mut first_row = None;
    let mut last_row = None;
    for run in laid_out.iter() {
        let geometry = run.geometry.as_ref().expect("painted text has geometry");
        assert_eq!(geometry.widths.len(), run.character_lengths.len());
        assert_eq!(geometry.positions.len(), run.character_lengths.len());
        assert!(geometry.positions.windows(2).all(|pair| pair[0] <= pair[1]));
        first_row.get_or_insert(geometry.bounds[1]);
        last_row = Some(geometry.bounds[1]);
    }
    assert!(first_row < last_row);
}

#[test]
fn accessible_inline_objects_preserve_text_positions_and_share_link_activation() {
    use plico_renderer::platform::EffectPayload;

    let document = Document::new(Text::from_html(
        r#"<p>See <a href="https://example.com/setup">Setup <strong>guide</strong></a>.</p>"#,
    ));
    let end = document.text().len();
    document.set_selection(end, end);
    document.insert_attachment(Attachment {
        image: None,
        name: "Diagram".into(),
        url: "local".into(),
        width: 70.,
        height: 25.,
    });
    let mut view = harness(document.clone(), [400., 150.]);
    view.paint();
    let accessible = view.widget().accessible_text().unwrap();
    let links: Vec<_> = accessible
        .runs
        .iter()
        .filter_map(|run| run.link.as_ref())
        .collect();
    assert_eq!(links.len(), 2);
    assert_eq!(links[0], links[1]);
    assert_eq!(links[0].label, "Setup guide");
    let image = accessible
        .visible
        .iter()
        .flat_map(|layout| layout.runs.iter())
        .find(|run| run.attachment.is_some())
        .unwrap();
    assert_eq!(image.attachment.as_ref().unwrap().label, "Diagram");
    assert_eq!(image.value, "\u{fffc}");
    let [x0, y0, x1, y1] = image.geometry.as_ref().unwrap().bounds;
    assert!(((x1 - x0) - 70.).abs() < 0.001);
    assert!(((y1 - y0) - 25.).abs() < 0.001);
    let start = links[0].start;
    assert!(
        view.widget_mut()
            .activate_accessible_text_link(accessible.revision, start)
    );
    assert_eq!(
        view.widget_mut().take_effect().unwrap().payload,
        EffectPayload::OpenUrl {
            url: "https://example.com/setup".into()
        }
    );
    document.set_text(Text::new("new document"));
    assert!(
        !view
            .widget_mut()
            .activate_accessible_text_link(accessible.revision, start)
    );
}
