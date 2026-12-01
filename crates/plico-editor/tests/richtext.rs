#[path = "richtext/clipboard_images.rs"]
mod clipboard_images;
use plico::Align;
use plico_editor::richtext::{
    Attachment, Attributes, Document, FormatState, InlineFormat, ListKind, OBJECT_REPLACEMENT,
    Paragraph, ParagraphStyle, Run, Text,
};

fn paragraph(text: &str, id: &str, heading: u8) -> Paragraph {
    Paragraph {
        style: ParagraphStyle {
            heading,
            id: id.into(),
            ..ParagraphStyle::default()
        },
        runs: vec![Run::new(text, Attributes::default())],
        ..Paragraph::default()
    }
}

#[test]
fn replacement_tracks_paragraph_styles_and_ids() {
    let text = Text::from_paragraphs([
        paragraph("章😀", "heading", 1),
        paragraph("本文", "body", 0),
        paragraph("末尾", "end", 2),
    ]);
    assert_eq!(text.len(), 8);
    assert_eq!(text.paragraph_range(2), 0..2);
    assert_eq!(text.paragraph_range(3), 3..5);

    let joined = text.replace(2..3, &Text::default());
    assert_eq!(joined.to_string(), "章😀本文\n末尾");
    assert_eq!(joined.paragraph(0).unwrap().style.id, "heading");
    assert_eq!(joined.paragraph(0).unwrap().style.heading, 1);
    assert!(std::ptr::eq(
        joined.paragraph(1).unwrap(),
        text.paragraph(2).unwrap()
    ));

    let removed = text.replace(0..3, &Text::default());
    assert_eq!(removed.paragraph(0).unwrap().style.id, "body");
    assert_eq!(removed.paragraph(0).unwrap().style.heading, 0);

    let split = text.replace_string(0..0, "\n", Attributes::default());
    assert_eq!(split.to_string(), "\n章😀\n本文\n末尾");
    assert!(split.paragraph(0).unwrap().style.id.is_empty());
    assert_eq!(split.paragraph(1).unwrap().style.id, "heading");
    let middle = text.replace_string(1..1, "\n", Attributes::default());
    assert_eq!(middle.paragraph(0).unwrap().style.id, "heading");
    assert!(middle.paragraph(1).unwrap().style.id.is_empty());
    assert_eq!(middle.paragraph(1).unwrap().style.heading, 1);

    let pasted = text.replace(
        3..3,
        &Text::from_paragraphs([
            paragraph("粘", "foreign-one", 3),
            paragraph("贴", "foreign-two", 4),
        ]),
    );
    assert_eq!(pasted.to_string(), "章😀\n粘\n贴本文\n末尾");
    assert_eq!(pasted.paragraph(1).unwrap().style.heading, 3);
    assert_eq!(pasted.paragraph(2).unwrap().style.heading, 4);
    assert!(pasted.paragraph(1).unwrap().style.id.is_empty());
    assert_eq!(pasted.paragraph(2).unwrap().style.id, "body");
}

#[test]
fn unicode_spans_and_attachments_survive_slicing_and_formatting() {
    let attachment = Attachment {
        image: None,
        width: 32.,
        height: 16.,
        name: "示意图".into(),
        url: "https://example.com/image".into(),
    };
    let text = Text::new("α乙\n終").replace_string(
        1..1,
        format!("{OBJECT_REPLACEMENT}{OBJECT_REPLACEMENT}é"),
        Attributes {
            attachment: Some(attachment.clone()),
            ..Attributes::default()
        },
    );
    assert_eq!(text.len(), 7);
    assert_eq!(text.plain_text(), "α示意图示意图é乙\n終");
    assert_eq!(text.attributes_at(1).attachment, Some(attachment.clone()));
    assert_eq!(text.attributes_at(2).attachment, Some(attachment.clone()));
    assert!(text.attributes_at(3).attachment.is_none());
    let formatted = text.format(1..5, |style| {
        style.attachment = None;
        style.underline = true;
    });
    assert_eq!(formatted.attributes_at(1).attachment, Some(attachment));
    assert!(formatted.attributes_at(4).underline);
    assert!(!formatted.attributes_at(5).underline);
    assert!(!text.attributes_at(4).underline);
    let slice = formatted.slice(2..6);
    assert_eq!(slice.to_string(), format!("{OBJECT_REPLACEMENT}é乙\n"));
    assert_eq!(slice.plain_text(), "示意图é乙\n");
    assert_eq!(slice.paragraph_count(), 2);
    assert_eq!(slice.paragraph(0).unwrap().runs.len(), 2);
}

#[test]
fn document_formatting_uses_selection_direction_and_undo_restores_styles() {
    let text = Text::new("你 and 😀").format(0..1, |style| style.weight = 700);
    let document = Document::new(text.clone());
    document.set_selection(3, 0);
    assert_eq!(document.formatting().bold, FormatState::Mixed);
    assert!(document.toggle(InlineFormat::Bold));
    assert_eq!(document.formatting().bold, FormatState::On);
    assert_eq!(document.selection(), [3, 0]);
    assert!(document.undo());
    assert!(document.text().same(&text));
    assert_eq!(document.selection(), [3, 0]);
    assert!(document.redo());
    assert_eq!(document.formatting().bold, FormatState::On);

    let end = text.len();
    document.set_selection(end, end);
    let before = document.revision();
    assert!(document.toggle(InlineFormat::Italic));
    assert_eq!(document.revision(), before);
    assert!(document.insert_text("é"));
    assert!(document.text().attributes_at(end).italic);
    assert!(document.undo());
    assert_eq!(document.text().len(), end);
    assert!(!document.typing_attributes().italic);
    assert!(document.redo());
    assert_eq!(document.selection(), [end + 1; 2]);
}

#[test]
fn text_at_link_code_and_tag_edges_inherits_only_extending_formats() {
    let attrs = Attributes {
        link: "https://example.com".into(),
        tag: "reference".into(),
        code: true,
        weight: 700,
        ..Attributes::default()
    };
    let original = Text::from_paragraphs([Paragraph {
        runs: vec![Run::new("αβ", attrs), Run::new("!", Attributes::default())],
        ..Paragraph::default()
    }]);
    let document = Document::new(original);
    document.set_selection(1, 1);
    assert!(document.typing_attributes().code);
    assert_eq!(document.typing_attributes().tag, "reference");
    document.insert_text("中");
    assert_eq!(document.text().attributes_at(1).link, "https://example.com");

    document.set_selection(3, 3);
    let typing = document.typing_attributes();
    assert!(typing.bold());
    assert!(!typing.code);
    assert!(typing.link.is_empty() && typing.tag.is_empty());
    document.set_link("https://example.org");
    assert_eq!(document.text().attributes_at(0).link, "https://example.org");
    document.insert_text("x");
    assert!(document.text().attributes_at(3).link.is_empty());
    assert!(document.text().attributes_at(3).bold());
}

#[test]
fn paragraph_commands_keep_ids_and_stop_at_the_end_of_a_whole_line_selection() {
    let document = Document::new(Text::new("α\n終"));
    let mut next = 0;
    document.identify_paragraphs(move || {
        next += 1;
        format!("paragraph-{next}")
    });
    document.set_selection(0, 2);
    document.toggle_list(ListKind::Tasks);
    document.toggle_checked(0);
    document.set_align(Align::Center);
    assert_eq!(document.text().paragraph_style_at(0).id, "paragraph-1");
    assert!(document.text().paragraph_style_at(0).checked);
    assert_eq!(document.text().paragraph_style_at(0).align, Align::Center);
    assert_eq!(document.text().paragraph_style_at(2).list, ListKind::None);
    document.set_selection(2, 2);
    document.insert_text("\r\n");
    assert_eq!(
        document.text().paragraph(1).unwrap().style.id,
        "paragraph-3"
    );
    assert_eq!(
        document.text().paragraph(2).unwrap().style.id,
        "paragraph-2"
    );
    assert!(document.undo());
    assert_eq!(document.text().paragraph_count(), 2);
    assert!(document.redo());
    assert_eq!(
        document.text().paragraph(1).unwrap().style.id,
        "paragraph-3"
    );
}

#[test]
fn many_splices_match_a_unicode_reference_and_share_unedited_paragraphs() {
    let initial = (0..1024)
        .map(|i| format!("行{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let original = Text::new(&initial);
    let mut reference: Vec<char> = initial.chars().collect();
    let mut text = original.clone();
    let fragments = ["", "🎨", "x\n", "\n\nβ", "終"];
    let mut random = 0xabcdefu64;
    for step in 0..300 {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let start = ((random >> 32) as usize) % (reference.len() + 1);
        let end = (start + step % 7).min(reference.len());
        let fragment = fragments[step % fragments.len()];
        reference.splice(start..end, fragment.chars());
        text = text.replace_string(start..end, fragment, Attributes::default());
        assert_eq!(text.len(), reference.len());
        assert_eq!(text.to_string(), reference.iter().collect::<String>());
        assert_eq!(
            text.paragraph_count(),
            reference.iter().filter(|&&c| c == '\n').count() + 1
        );
    }
    assert_eq!(original.to_string(), initial);
}

#[test]
fn typing_coalesces_using_the_host_clock_and_format_changes_break_undo_groups() {
    use std::time::Duration;
    let document = Document::default();
    document.type_text("a", Duration::ZERO);
    document.type_text("你", Duration::from_millis(800));
    document.type_text("😀", Duration::from_millis(1900));
    document.toggle(InlineFormat::Bold);
    document.type_text("!", Duration::from_millis(2000));
    assert_eq!(document.text().to_string(), "a你😀!");
    assert!(document.text().attributes_at(3).bold());
    assert!(document.undo());
    assert_eq!(document.text().to_string(), "a你😀");
    assert!(document.undo());
    assert_eq!(document.text().to_string(), "a你");
    assert!(document.undo());
    assert!(document.text().is_empty());
    assert!(document.redo());
    assert_eq!(document.text().to_string(), "a你");
    document.break_undo_coalescing();
    document.type_text("終", Duration::from_millis(2200));
    document.undo();
    assert_eq!(document.text().to_string(), "a你");
}

#[test]
fn json_preserves_styles_ids_and_terminal_typing_attributes() {
    let text = Text::from_paragraphs([
        Paragraph {
            style: ParagraphStyle {
                quote: true,
                quote_depth: 2,
                list: ListKind::Tasks,
                indent: 1,
                checked: true,
                id: "note".into(),
                ..ParagraphStyle::default()
            },
            runs: vec![Run::new(
                "你",
                Attributes {
                    italic: true,
                    ..Attributes::default()
                },
            )],
            ..Paragraph::default()
        },
        Paragraph {
            end_attributes: Some(Attributes {
                weight: 700,
                ..Attributes::default()
            }),
            ..Paragraph::default()
        },
    ]);
    let json = serde_json::to_string(&text).unwrap();
    let restored: Text = serde_json::from_str(&json).unwrap();
    assert_eq!(text, restored);
    assert_eq!(restored.to_string(), "你\n");
    assert!(restored.attributes_at(restored.len()).bold());
}

#[test]
fn html_roundtrip_preserves_native_structure_and_omits_unsafe_markup() {
    let html = r##"<script>bad script</script><h2 style="text-align:center">A &amp; B</h2>
        <blockquote><blockquote><p><a href="https://example.test"><strong>中文</strong></a>
        <a href="javascript:alert(0)">plain</a></p></blockquote></blockquote>
        <ul><li><input type="checkbox" checked>done<ol><li>nested</li></ol></li><li>open</li></ul>
        <pre><code>  if a &lt; b
    test()</code></pre><p><img src="/asset.png" alt="picture" width="32" height="16"></p>"##;
    let text = Text::from_html(html);
    assert_eq!(text.paragraph(0).unwrap().style.heading, 2);
    assert_eq!(text.paragraph(0).unwrap().style.align, Align::Center);
    let quote = text.paragraph(1).unwrap();
    assert_eq!(quote.style.quote_depth, 2);
    assert_eq!(quote.runs[0].attributes.link, "https://example.test");
    assert!(quote.runs[0].attributes.bold());
    assert!(quote.runs.last().unwrap().attributes.link.is_empty());
    let list: Vec<_> = text
        .paragraphs()
        .filter(|paragraph| paragraph.style.list != ListKind::None)
        .collect();
    assert_eq!(list[0].style.list, ListKind::Tasks);
    assert!(list[0].style.checked);
    assert_eq!(list[1].style.list, ListKind::Numbers);
    assert_eq!(list[1].style.indent, 1);
    assert_eq!(list[2].style.list, ListKind::Bullets);
    assert!(text.plain_text().contains("  if a < b\n    test()"));
    assert!(text.plain_text().ends_with("picture"));
    assert!(!text.plain_text().contains("bad script"));
    let exported = text.to_html(plico::Theme::light());
    assert!(!exported.contains("javascript:"));
    assert_eq!(Text::from_html(&exported), text);
}

#[test]
fn markdown_round_trips_structure_and_inline_formats() {
    let source = concat!(
        "## C\\#\n\n",
        "> > - [x] **已完成**\n",
        "> >     1. *nested* with <u>under</u> and ~~old~~\n",
        "> >     2. [ref](<https://example.org/a(b)>)\n\n",
        "![a *cat*](cat.png) and `` `word` ``\n\n",
        "````\n  keep indent\n\n```\n````",
    );
    let text = Text::from_markdown(source);
    assert_eq!(text.paragraph(0).unwrap().style.heading, 2);
    let task = &text.paragraph(1).unwrap().style;
    assert_eq!(
        (task.list, task.checked, task.quote_depth),
        (ListKind::Tasks, true, 2)
    );
    let nested = &text.paragraph(2).unwrap().style;
    assert_eq!((nested.indent, nested.list), (1, ListKind::Numbers));
    let attachment = text.paragraph(4).unwrap().runs[0]
        .attributes
        .attachment
        .as_ref()
        .unwrap();
    assert_eq!((&*attachment.name, &*attachment.url), ("a cat", "cat.png"));
    assert!(text.paragraph(5).unwrap().style.code_block);
    let markdown = text.to_markdown();
    assert_eq!(Text::from_markdown(&markdown), text, "{markdown}");
}

#[test]
fn markdown_distinguishes_empty_tasks_from_escaped_brackets() {
    let text = Text::from_markdown("- [ ]\n- [X]\n- \\[ \\]\n- [x] ready");
    for (index, kind, checked, expected) in [
        (0, ListKind::Tasks, false, ""),
        (1, ListKind::Tasks, true, ""),
        (2, ListKind::Bullets, false, "[ ]"),
        (3, ListKind::Tasks, true, "ready"),
    ] {
        let paragraph = text.paragraph(index).unwrap();
        assert_eq!(
            (paragraph.style.list, paragraph.style.checked),
            (kind, checked)
        );
        assert_eq!(
            paragraph
                .runs
                .iter()
                .map(|run| run.text.as_str())
                .collect::<String>(),
            expected
        );
    }
    let markdown = text.to_markdown();
    assert_eq!(Text::from_markdown(&markdown), text, "{markdown}");
}

#[test]
fn markdown_falls_back_to_inline_html_at_ambiguous_boundaries() {
    let mixed = Text::from_paragraphs([Paragraph {
        runs: vec![
            Run::new(
                "foo.",
                Attributes {
                    weight: 700,
                    ..Attributes::default()
                },
            ),
            Run::new("bar", Attributes::default()),
            Run::new(
                "`code`",
                Attributes {
                    code: true,
                    underline: true,
                    ..Attributes::default()
                },
            ),
            Run::new(
                "  ",
                Attributes {
                    code: true,
                    ..Attributes::default()
                },
            ),
        ],
        ..Paragraph::default()
    }]);
    let markdown = mixed.to_markdown();
    assert!(markdown.contains("<strong>foo.</strong>"), "{markdown}");
    assert_eq!(Text::from_markdown(&markdown), mixed, "{markdown}");
}

#[test]
fn markdown_flattens_tables_and_footnotes_and_filters_link_destinations() {
    let text = Text::from_markdown(concat!(
        "| a | b |\n|---|---|\n| 1 | **2** |\n\n",
        "See[^note] [unsafe](javascript:alert(1)).\n\n",
        "[^note]: > <blockquote><p>inner <b>bold</b></p></blockquote>",
    ));
    assert_eq!(
        text.to_string(),
        "a\tb\n1\t2\nSee[note] unsafe.\n[note] inner bold"
    );
    assert!(text.paragraph(0).unwrap().runs[0].attributes.bold());
    assert!(
        text.paragraph(2)
            .unwrap()
            .runs
            .iter()
            .all(|run| run.attributes.link.is_empty())
    );
    let quote = text.paragraph(3).unwrap();
    assert_eq!(quote.style.quote_depth, 2);
    assert!(quote.runs.last().unwrap().attributes.bold());
}

#[test]
fn markdown_keeps_quoted_list_continuations_inside_the_item() {
    let source = "> l1\n>\n> > 1. **first**  \n> >    second\n> >\n> >    ```\n> >    code\n> >    ```\n> > 2. next\n> >\n> > > l3";
    let text = Text::from_markdown(source);
    assert_eq!(text.paragraph(2).unwrap().style.indent, 1);
    assert!(text.paragraph(3).unwrap().style.code_block);
    let markdown = text.to_markdown();
    assert!(markdown.contains("> > 2. next"), "{markdown}");
    assert_eq!(Text::from_markdown(&markdown), text, "{markdown}");
}

#[test]
fn rtf_import_retains_textedit_and_wordpad_formatting() {
    let source = br#"{\rtf1\ansi\ansicpg1252
{\fonttbl\f0 Helvetica;}{\*\listtable\ls2 ignored}
\pard\qc \f0 caf\'e9 {\b bold} {\i italic} {\ul link} {\strike old}
\par\pard\ls1\ilvl2{\listtext 3.\tab}Numbered\par
\pard{\pntext\bullet\tab}Bullet\par
\pard\qr{\field{\*\fldinst HYPERLINK "https://example.com/a"}{\fldrslt site}}
 {\field{\*\fldinst HYPERLINK \\l "top"}{\fldrslt up}}
 {\field{\*\fldinst HYPERLINK "javascript:alert(1)"}{\fldrslt unsafe}}
 visible{\v hidden} text
}"#;
    let text = Text::from_rtf(source);
    let plain = "café bold italic link old\nNumbered\nBullet\nsite up unsafe visible text";
    assert_eq!(text.to_string(), plain);
    assert!(text.attributes_at(plain.find("bold").unwrap()).bold());
    assert!(text.attributes_at(plain.find("italic").unwrap()).italic);
    assert!(text.attributes_at(plain.find("link").unwrap()).underline);
    assert!(
        text.attributes_at(plain.find(" old").unwrap() + 1)
            .strikethrough
    );
    assert_eq!(
        text.attributes_at(plain.find("site").unwrap()).link,
        "https://example.com/a"
    );
    assert_eq!(text.attributes_at(plain.find("up").unwrap()).link, "#top");
    assert!(
        text.attributes_at(plain.find("unsafe").unwrap())
            .link
            .is_empty()
    );
    assert_eq!(text.paragraph(0).unwrap().style.align, Align::Center);
    let numbered = &text.paragraph(1).unwrap().style;
    assert_eq!(numbered.list, ListKind::Numbers);
    assert_eq!(numbered.indent, 2);
    assert_eq!(text.paragraph(2).unwrap().style.list, ListKind::Bullets);
    assert_eq!(text.paragraph(3).unwrap().style.align, Align::End);
}

#[test]
fn rtf_unicode_fallback_and_ignored_binary_respect_group_boundaries() {
    let mut source = br"{\rtf1\ansi\uc1 \u20013\'3f{\uc0\u25991} \u-10179?\u-8704? ".to_vec();
    source.extend_from_slice(br"{\pict\bin4 ");
    source.extend_from_slice(b"{\\}\x00");
    source.extend_from_slice(br"}\u8364\~ end}");
    source.extend_from_slice(b"\x00\x00");
    assert_eq!(Text::from_rtf(&source).to_string(), "中文 😀 € end");

    for invalid in [
        &b"plain text"[..],
        br"{\rtf1 unterminated",
        br"{\rtf1 doc}{extra}",
        br"{\rtf1{\pict\bin500 x}}",
    ] {
        assert!(Text::from_rtf(invalid).is_empty(), "{invalid:?}");
    }
}
