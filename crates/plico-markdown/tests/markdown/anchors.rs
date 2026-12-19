use plico_markdown::ViewOptions;
mod anchor_document;

use anchor_document::{filler, resolve};
use plico_markdown::{AnchorResolver, Stream};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point, SemanticAction, SemanticRole, UiEvent,
    WheelDeltaMode,
};
use plico_tree::{Size, TreeTester, prelude::*};

fn panel(ui: &mut Ui<'_>, stream: &mut Stream, anchor: Option<AnchorResolver<'_>>) {
    scroll().size_full().show(ui, |ui| {
        stream.show_with_options(
            ui,
            ViewOptions {
                anchor_block: anchor,
                on_open_url: Some(&mut |_| panic!("anchor opened externally")),
                ..ViewOptions::default()
            },
        );
    });
}

struct Preview(Stream);
impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        panel(ui, &mut self.0, None);
    }
}

fn click<V: TreeView>(ui: &mut TreeTester<V>, label: &str) {
    let rect = ui.text_caret(label, 2).unwrap();
    ui.click_point((rect.x0 + 0.1) as f32, rect.center().y as f32);
}

fn offsets<V: TreeView>(ui: &TreeTester<V>) -> Vec<f32> {
    ui.scroll_offsets(ScrollAxis::Vertical)
}

fn visible<V: TreeView>(ui: &TreeTester<V>, label: &str) -> bool {
    ui.text_bounds(label)
        .is_some_and(|rect| rect.y0 >= -0.1 && rect.y1 <= 200.1)
}

fn top<V: TreeView>(ui: &mut TreeTester<V>) {
    ui.send_event(UiEvent::scroll(
        Point { x: 60., y: 80. },
        [0., -10000.],
        WheelDeltaMode::Pixel,
    ));
    assert_eq!(offsets(ui), vec![0.]);
}

#[test]
fn heading_links_resolve_formatted_unicode_slugs_without_an_external_effect() {
    let markdown = format!(
        "[Jump](#B%C3%BCcher-%E7%AB%A0_42)\n\n{}# *Bücher* 章_42!\n\nEnd.",
        filler()
    );
    let mut ui = TreeTester::with_viewport(
        Preview(crate::stream(&markdown, true)),
        Size::new(400., 200.),
    );
    assert!(!visible(&ui, "Bücher 章_42!"));
    click(&mut ui, "Jump");
    ui.frame();
    assert!(visible(&ui, "Bücher 章_42!"));
    assert!(ui.source.take_effect().is_none());
    top(&mut ui);

    let target = ui
        .source
        .semantics()
        .expect_node(SemanticRole::Link, "Jump")
        .id;
    ui.perform_action(SemanticAction::Click { target });
    assert!(visible(&ui, "Bücher 章_42!"));
    assert!(ui.source.take_effect().is_none());
}

#[test]
fn programmatic_anchor_is_one_shot_and_can_be_reissued() {
    let markdown = format!("# Intro\n\n{}# Target\n\nEnd.", filler());
    let mut stream = crate::stream(&markdown, true);
    stream.reveal_anchor("#TARGET");
    let mut ui = TreeTester::with_viewport(Preview(stream), Size::new(400., 200.));
    assert!(visible(&ui, "Target"));
    top(&mut ui);
    ui.source.request_rebuild();
    ui.frame();
    assert_eq!(offsets(&ui), vec![0.]);
    ui.source
        .update(|preview| preview.0.reveal_anchor("target"));
    ui.frame();
    assert!(visible(&ui, "Target"));
}

#[test]
fn streamed_anchor_waits_for_a_finished_matching_heading() {
    let markdown = format!("[Jump](#target)\n\n{}", filler());
    let mut ui = TreeTester::with_viewport(
        Preview(crate::stream(&markdown, false)),
        Size::new(400., 200.),
    );
    for name in ["Tab", "Enter"] {
        assert!(
            ui.source
                .handle_event(UiEvent::Key(KeyEvent::logical(
                    KeyPhase::Down,
                    name,
                    Modifiers::empty()
                )))
                .handled
        );
    }
    ui.frame();
    assert_eq!(offsets(&ui), vec![0.]);

    ui.source.update(|preview| preview.0.push("# Target"));
    ui.frame();
    assert_eq!(offsets(&ui), vec![0.]);
    ui.source
        .update(|preview| preview.0.push(" pending\n\n# Target\n\n"));
    ui.frame();
    assert!(visible(&ui, "Target"));
    assert!(ui.source.take_effect().is_none());
}

#[test]
fn matching_anchor_names_in_neighboring_previews_stay_scoped() {
    struct Pair {
        first: Stream,
        second: Stream,
    }
    impl TreeView for Pair {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().size_full().show(ui, |ui| {
                for (key, stream) in [("left", &mut self.first), ("right", &mut self.second)] {
                    column()
                        .key(key)
                        .width(0.)
                        .grow(1.)
                        .height_full()
                        .show(ui, |ui| panel(ui, stream, None));
                }
            });
        }
    }
    let first = crate::stream(&format!("# Intro\n\n{}# Target\n\nEnd.", filler()), true);
    let second = crate::stream(
        &format!("[Right jump](#target)\n\n{}# Target\n\nEnd.", filler()),
        true,
    );
    let mut ui = TreeTester::with_viewport(Pair { first, second }, Size::new(480., 200.));
    click(&mut ui, "Right jump");
    ui.frame();
    let offsets = offsets(&ui);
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
    let mut ui = TreeTester::with_viewport(
        Preview(crate::stream(&markdown, true)),
        Size::new(400., 200.),
    );
    assert!(!visible(&ui, "Chapitre 章!"));

    click(&mut ui, "Jump");
    ui.frame();
    assert!(visible(&ui, "Chapitre 章!"));
    assert!(!visible(&ui, "Chapitre 章"));
    assert!(ui.source.take_effect().is_none());
    let snapshot = ui.source.semantics();
    let heading = snapshot.expect_node(SemanticRole::Heading, "Chapitre 章!");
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
    let mut ui = TreeTester::with_viewport(
        Preview(crate::stream(&markdown, false)),
        Size::new(400., 200.),
    );
    click(&mut ui, "Jump");
    ui.frame();
    assert_eq!(offsets(&ui), vec![0.]);

    ui.source
        .update(|preview| preview.0.push(" pending\n  ## Target\n"));
    ui.frame();
    assert!(visible(&ui, "Target"));
    assert!(ui.source.take_effect().is_none());
}

struct CustomPreview {
    stream: Stream,
    resolve: AnchorResolver<'static>,
}

impl TreeView for CustomPreview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        panel(ui, &mut self.stream, Some(self.resolve));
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
    let mut ui = TreeTester::with_viewport(
        CustomPreview {
            stream: crate::stream(&markdown, true),
            resolve: &resolve,
        },
        Size::new(400., 200.),
    );
    click(&mut ui, "Click here");
    ui.frame();
    assert!(visible(&ui, "Destination ^Case"));
    assert!(!visible(&ui, "Target"));
    assert!(ui.source.take_effect().is_none());

    top(&mut ui);
    ui.source.update(|view| view.stream.reveal_anchor("target"));
    ui.frame();
    assert!(visible(&ui, "Destination ^Case"));

    top(&mut ui);
    ui.source
        .update(|view| view.stream.reveal_anchor("FOREIGN"));
    ui.frame();
    assert!(visible(&ui, "Foreign"));
}

#[test]
fn unresolved_custom_anchor_retries_as_the_stream_grows_then_settles() {
    let markdown = format!(
        "[Jump](#%5ELate)

{}",
        filler()
    );
    let mut ui = TreeTester::with_viewport(
        CustomPreview {
            stream: crate::stream(&markdown, false),
            resolve: &resolve,
        },
        Size::new(400., 200.),
    );
    click(&mut ui, "Jump");
    ui.frame();
    assert_eq!(offsets(&ui), vec![0.]);

    ui.source.update(|view| {
        view.stream.push(
            "New destination ^Late
",
        )
    });
    ui.frame();
    assert!(visible(&ui, "New destination ^Late"));
    top(&mut ui);
    ui.source.request_rebuild();
    ui.frame();
    assert_eq!(offsets(&ui), vec![0.]);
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
    let mut ui = TreeTester::with_viewport(
        CustomPreview {
            stream: crate::stream(&markdown, true),
            resolve: &resolve,
        },
        Size::new(400., 200.),
    );
    ui.source.update(|view| view.stream.reveal_anchor("#^item"));
    ui.frame();
    assert!(visible(&ui, "Current ^item"));

    top(&mut ui);
    ui.source.update(|view| view.stream.reveal_anchor("^row"));
    ui.frame();
    assert!(visible(&ui, "Header"));
    assert!(!visible(&ui, "Target ^cell"));
    let row_offsets = ui.scroll_offsets(ScrollAxis::Vertical);

    let (port, _, _) = ui.scroll_viewports(ScrollAxis::Horizontal)[0];
    assert!(
        ui.source
            .handle_event(UiEvent::scroll(
                Point {
                    x: port.center().x,
                    y: (port.y0 + 15.).min(port.y1)
                },
                [30., 0.],
                WheelDeltaMode::Pixel
            ))
            .handled
    );
    ui.frame();
    let horizontal_offset = ui.scroll_offsets(ScrollAxis::Horizontal)[0];
    assert!(horizontal_offset > 0.);

    top(&mut ui);
    ui.source.update(|view| view.stream.reveal_anchor("^cell"));
    ui.frame();
    assert_eq!(ui.scroll_offsets(ScrollAxis::Vertical), row_offsets);
    assert_eq!(
        ui.scroll_offsets(ScrollAxis::Horizontal)[0],
        horizontal_offset
    );
    assert!(!visible(&ui, "Target ^cell"));
}
