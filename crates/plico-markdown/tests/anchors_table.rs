use plico_markdown::ViewOptions;
#[path = "support/anchor_document.rs"]
mod anchor_document;

use anchor_document::{filler, resolve};
use plico_markdown::{AnchorResolver, Stream};
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

fn stream(markdown: &str, finished: bool) -> Stream {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(markdown);
    if finished {
        stream.finish();
    }
    stream
}

fn visible(ui: &TreeTester<CustomPreview>, label: &str) -> bool {
    ui.text_bounds(label)
        .is_some_and(|bounds| bounds.y0 >= -0.1 && bounds.y1 <= 200.1)
}

fn top(ui: &mut TreeTester<CustomPreview>) {
    ui.source.handle_event(UiEvent::Wheel(WheelEvent {
        position: Point { x: 60., y: 80. },
        delta_x: 0.,
        delta_y: -10000.,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    }));
    ui.frame();
    assert_eq!(ui.scroll_offsets(ScrollAxis::Vertical), vec![0.]);
}

struct CustomPreview {
    stream: Stream,
    resolve: AnchorResolver<'static>,
}

impl TreeView for CustomPreview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        scroll().size_full().show(ui, |ui| {
            self.stream.show_with_options(
                ui,
                ViewOptions {
                    anchor_block: Some(self.resolve),
                    ..ViewOptions::default()
                },
            );
        });
    }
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
            stream: stream(&markdown, true),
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
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point {
                    x: port.center().x,
                    y: (port.y0 + 15.).min(port.y1)
                },
                delta_x: 30.,
                delta_y: 0.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }))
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
