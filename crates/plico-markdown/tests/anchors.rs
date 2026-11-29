use plico::prelude::*;
use plico_markdown::{
    AnchorBlock, AnchorResolver, Block, BlockKind, Document, Stream, ViewOptions,
};
use plico_renderer::{
    FrameSource, GesturePhase, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, PointerProperties, SemanticAction, SemanticRole, TextContext, UiEvent,
    WheelDeltaMode, WheelEvent, scene::layout_node_paragraph,
};
use plico_runtime::{HostView, Source};

fn stream(markdown: &str, finished: bool) -> Stream {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(markdown);
    if finished {
        stream.finish();
    }
    stream
}

fn panel(cx: &mut UiContext, stream: &mut Stream) {
    column(cx)
        .width_percent(100.)
        .height_percent(100.)
        .min_width(0.)
        .scroll_y(true)
        .children(|cx| stream.show(cx));
}

struct Preview(Stream);
impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        panel(cx, &mut self.0);
    }
}

fn filler() -> String {
    "A paragraph before the destination.\n\n".repeat(26)
}

fn click<V: HostView>(source: &mut Source<V>, text: &mut TextContext, label: &str) {
    let node = source
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some(label))
        .unwrap();
    let rect = layout_node_paragraph(text, node)
        .unwrap()
        .caret_rect(2)
        .unwrap();
    let point = Point {
        x: f64::from(node.content_origin[0] + rect[0]) + 0.1,
        y: f64::from(node.content_origin[1] + (rect[1] + rect[3]) / 2.),
    };
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        assert!(
            source
                .handle_event(UiEvent::Pointer(PointerEvent {
                    phase,
                    position: point,
                    button: Some(PointerButton::Primary),
                    buttons: if phase == PointerPhase::Down { 1 } else { 0 },
                    modifiers: Modifiers::empty(),
                    properties: PointerProperties::default(),
                }))
                .handled
        );
    }
}

fn offsets<V: HostView>(source: &Source<V>) -> Vec<f32> {
    source
        .placed_nodes()
        .iter()
        .filter(|node| node.scroll.scrollable[1])
        .map(|node| node.scroll.offset[1])
        .collect()
}

fn visible<V: HostView>(source: &Source<V>, label: &str) -> bool {
    source.placed_nodes().iter().any(|node| {
        node.paint.text.as_deref() == Some(label) && node.rect[1] >= -0.1 && node.rect[3] <= 200.1
    })
}

fn top<V: HostView>(source: &mut Source<V>, text: &mut TextContext) {
    source.handle_event(UiEvent::Wheel(WheelEvent {
        position: Point { x: 60., y: 80. },
        delta_x: 0.,
        delta_y: -10000.,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    }));
    source.build_frame(text, 400, 200);
    assert_eq!(offsets(source), vec![0.]);
}

#[test]
fn heading_links_resolve_formatted_unicode_slugs_without_an_external_effect() {
    let markdown = format!(
        "[Jump](#B%C3%BCcher-%E7%AB%A0_42)\n\n{}# *Bücher* 章_42!\n\nEnd.",
        filler()
    );
    let mut source = Source::new(Preview(stream(&markdown, true)));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 200);
    assert!(!visible(&source, "Bücher 章_42!"));
    click(&mut source, &mut text, "Jump");
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Bücher 章_42!"));
    assert!(source.take_effect().is_none());
    top(&mut source, &mut text);

    source.set_semantics_enabled(true);
    let target = source
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::Link, "Jump", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Bücher 章_42!"));
    assert!(source.take_effect().is_none());
}

#[test]
fn programmatic_anchor_is_one_shot_and_can_be_reissued() {
    let markdown = format!("# Intro\n\n{}# Target\n\nEnd.", filler());
    let mut stream = stream(&markdown, true);
    stream.reveal_anchor("#TARGET");
    let mut source = Source::new(Preview(stream));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Target"));
    top(&mut source, &mut text);
    source.request_rebuild();
    source.build_frame(&mut text, 400, 200);
    assert_eq!(offsets(&source), vec![0.]);
    source.update(|preview| preview.0.reveal_anchor("target"));
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Target"));
}

#[test]
fn streamed_anchor_waits_for_a_finished_matching_heading() {
    let markdown = format!("[Jump](#target)\n\n{}", filler());
    let mut source = Source::new(Preview(stream(&markdown, false)));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 200);
    for name in ["Tab", "Enter"] {
        assert!(
            source
                .handle_event(UiEvent::Key(KeyEvent::logical(
                    KeyPhase::Down,
                    name,
                    Modifiers::empty()
                )))
                .handled
        );
    }
    source.build_frame(&mut text, 400, 200);
    assert_eq!(offsets(&source), vec![0.]);

    source.update(|preview| preview.0.push("# Target"));
    source.build_frame(&mut text, 400, 200);
    assert_eq!(offsets(&source), vec![0.]);
    source.update(|preview| preview.0.push(" pending\n\n# Target\n\n"));
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Target"));
    assert!(source.take_effect().is_none());
}

#[test]
fn matching_anchor_names_in_neighboring_previews_stay_scoped() {
    struct Pair {
        first: Stream,
        second: Stream,
    }
    impl HostView for Pair {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            row(cx)
                .width_percent(100.)
                .height_percent(100.)
                .children(|cx| {
                    for (key, stream) in [("left", &mut self.first), ("right", &mut self.second)] {
                        column(cx)
                            .key(key)
                            .width_percent(50.)
                            .height_percent(100.)
                            .children(|cx| panel(cx, stream));
                    }
                });
        }
    }
    let first = stream(&format!("# Intro\n\n{}# Target\n\nEnd.", filler()), true);
    let second = stream(
        &format!("[Right jump](#target)\n\n{}# Target\n\nEnd.", filler()),
        true,
    );
    let mut source = Source::new(Pair { first, second });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 480, 200);
    click(&mut source, &mut text, "Right jump");
    source.build_frame(&mut text, 480, 200);
    let offsets = offsets(&source);
    assert_eq!(offsets.len(), 2);
    assert_eq!(offsets[0], 0.);
    assert!(offsets[1] > 0.);
}

#[test]
fn jumps_to_a_heading_inside_a_list_in_a_long_quote_before_a_duplicate() {
    let preceding = "> A quoted paragraph before the heading.\n>\n".repeat(24);
    let markdown = format!(
        "[Jump](#chapitre-%E7%AB%A0)\n\n{preceding}> - Introduction\n>   \n>   ### *Chapitre* 章!\n>   \n>   After the nested heading.\n\n{}### Chapitre 章\n",
        filler(),
    );
    let mut source = Source::new(Preview(stream(&markdown, true)));
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.build_frame(&mut text, 400, 200);
    assert!(!visible(&source, "Chapitre 章!"));

    click(&mut source, &mut text, "Jump");
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Chapitre 章!"));
    assert!(!visible(&source, "Chapitre 章"));
    assert!(source.take_effect().is_none());
    let snapshot = source.semantic_snapshot().unwrap();
    let heading = snapshot
        .node_by_role(SemanticRole::Heading, "Chapitre 章!", None)
        .unwrap();
    assert_eq!(heading.states.heading_level, Some(3));
    assert!(
        snapshot
            .nodes
            .iter()
            .any(|node| node.role == SemanticRole::ListItem)
    );
}

#[test]
fn streamed_nested_heading_can_change_before_its_line_is_closed() {
    let markdown = format!("[Jump](#target)\n\n{}- Group\n  ## Target", filler());
    let mut source = Source::new(Preview(stream(&markdown, false)));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 200);
    click(&mut source, &mut text, "Jump");
    source.build_frame(&mut text, 400, 200);
    assert_eq!(offsets(&source), vec![0.]);

    source.update(|preview| preview.0.push(" pending\n  ## Target\n"));
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Target"));
    assert!(source.take_effect().is_none());
}

struct CustomPreview {
    stream: Stream,
    resolve: AnchorResolver<'static>,
}

impl HostView for CustomPreview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width_percent(100.)
            .height_percent(100.)
            .scroll_y(true)
            .children(|cx| {
                self.stream.show_with_options(
                    cx,
                    ViewOptions {
                        anchor_block: Some(self.resolve),
                        ..ViewOptions::default()
                    },
                );
            });
    }
}

fn find_block<'a>(blocks: &'a [Block], matches: &impl Fn(&Block) -> bool) -> Option<&'a Block> {
    blocks.iter().find_map(|block| {
        if matches(block) {
            Some(block)
        } else {
            find_block(&block.children, matches)
        }
    })
}

fn resolve<'a>(doc: &'a Document, name: &str) -> Option<AnchorBlock<'a>> {
    match name {
        "^Case" | "target" | "^Late" => {
            let suffix = if name == "target" { "^Case" } else { name };
            find_block(doc.blocks(), &|block| {
                block.kind == BlockKind::Paragraph && block.text.ends_with(suffix)
            })
            .map(AnchorBlock::from)
        }
        "^item" => find_block(doc.blocks(), &|block| {
            block.kind == BlockKind::Item
                && block
                    .children
                    .first()
                    .is_some_and(|child| child.text.ends_with(name))
        })
        .map(AnchorBlock::from),
        "^cell" | "^row" => {
            let table = find_block(doc.blocks(), &|block| block.table.is_some())?
                .table
                .as_ref()?;
            if name == "^row" {
                table.rows.last().map(AnchorBlock::from)
            } else {
                table
                    .rows
                    .iter()
                    .flat_map(|row| &row.cells)
                    .find(|cell| cell.text.ends_with(name))
                    .map(AnchorBlock::from)
            }
        }
        "FOREIGN" => {
            static OTHER: std::sync::OnceLock<Document> = std::sync::OnceLock::new();
            let doc = OTHER.get_or_init(|| {
                let mut document = Document::default();
                document.update("Other document", std::time::Duration::ZERO);
                document
            });
            doc.blocks().first().map(AnchorBlock::from)
        }
        _ => None,
    }
}

#[test]
fn custom_links_preserve_fragment_case_and_override_heading_resolution() {
    let markdown = format!(
        "[Click here](#%5ECase)

{}# Target

{}Destination ^Case

{}# Foreign

End.",
        filler(),
        filler(),
        filler()
    );
    let mut source = Source::new(CustomPreview {
        stream: stream(&markdown, true),
        resolve: &resolve,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 200);
    click(&mut source, &mut text, "Click here");
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Destination ^Case"));
    assert!(!visible(&source, "Target"));
    assert!(source.take_effect().is_none());

    top(&mut source, &mut text);
    source.update(|view| view.stream.reveal_anchor("target"));
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Destination ^Case"));

    top(&mut source, &mut text);
    source.update(|view| view.stream.reveal_anchor("FOREIGN"));
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Foreign"));
}

#[test]
fn custom_list_items_reveal_the_item_and_table_rows_or_cells_reveal_the_table() {
    let markdown = format!(
        "{}- Earlier item
- Current ^item

{}| Header | A value column with a very long heading that makes the table scroll sideways |
| --- | --- |
{}| Final | Target ^cell |
",
        filler(),
        filler(),
        "| Row | Cell |
"
        .repeat(20)
    );
    let mut source = Source::new(CustomPreview {
        stream: stream(&markdown, true),
        resolve: &resolve,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 200);
    source.update(|view| view.stream.reveal_anchor("#^item"));
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Current ^item"));

    top(&mut source, &mut text);
    source.update(|view| view.stream.reveal_anchor("^row"));
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "Header"));
    assert!(!visible(&source, "Target ^cell"));
    let row_offsets = offsets(&source);

    let table_scroll = |source: &Source<CustomPreview>| {
        source
            .placed_nodes()
            .iter()
            .find(|node| node.scroll.scrollable[0])
            .unwrap()
            .scroll
    };
    let [left, top_y, right, bottom] = table_scroll(&source).port;
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point {
                    x: f64::from(left + right) * 0.5,
                    y: f64::from((top_y + 15.).min(bottom))
                },
                delta_x: 30.,
                delta_y: 0.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }))
            .handled
    );
    source.build_frame(&mut text, 400, 200);
    let horizontal_offset = table_scroll(&source).offset[0];
    assert!(horizontal_offset > 0.);

    top(&mut source, &mut text);
    source.update(|view| view.stream.reveal_anchor("^cell"));
    source.build_frame(&mut text, 400, 200);
    assert_eq!(offsets(&source), row_offsets);
    assert_eq!(table_scroll(&source).offset[0], horizontal_offset);
    assert!(!visible(&source, "Target ^cell"));
}

#[test]
fn unresolved_custom_anchor_retries_as_the_stream_grows_then_settles() {
    let markdown = format!(
        "[Jump](#%5ELate)

{}",
        filler()
    );
    let mut source = Source::new(CustomPreview {
        stream: stream(&markdown, false),
        resolve: &resolve,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 200);
    click(&mut source, &mut text, "Jump");
    source.build_frame(&mut text, 400, 200);
    assert_eq!(offsets(&source), vec![0.]);

    source.update(|view| {
        view.stream.push(
            "New destination ^Late
",
        )
    });
    source.build_frame(&mut text, 400, 200);
    assert!(visible(&source, "New destination ^Late"));
    top(&mut source, &mut text);
    source.request_rebuild();
    source.build_frame(&mut text, 400, 200);
    assert_eq!(offsets(&source), vec![0.]);
}
