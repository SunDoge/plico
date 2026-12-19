mod copy_selection;
mod document_copy;
mod inline_navigation;

use plico_markdown::{RevealUnit, Stream, ViewOptions};
use plico_renderer::{
    ClipboardRequest, FrameSource, Modifiers, Point, PointerButton, PointerPhase, UiEvent,
    platform::ClipboardContent,
};
use plico_tree::{Size, TreeTester, prelude::*};

struct Preview {
    stream: Stream,
    opened: Vec<String>,
}

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.stream.show_with_options(
            ui,
            ViewOptions {
                on_open_url: Some(&mut |url| self.opened.push(url)),
                ..ViewOptions::default()
            },
        );
    }
}

fn stream(markdown: &str) -> Stream {
    let mut stream = Stream::default();
    stream.unit = RevealUnit::AtOnce;
    stream.reduced_motion = true;
    stream.push(markdown);
    stream
}

fn preview(markdown: &str) -> TreeTester<Preview> {
    TreeTester::with_viewport(
        Preview {
            stream: stream(markdown),
            opened: Vec::new(),
        },
        Size::new(400., 280.),
    )
}

pub(super) fn caret<V: TreeView>(ui: &TreeTester<V>, shown: &str, byte: usize) -> Point {
    let rect = ui.text_caret(shown, byte).unwrap();
    Point {
        x: rect.x0 + 0.1,
        y: rect.center().y,
    }
}

fn pointer(phase: PointerPhase, position: Point) -> UiEvent {
    UiEvent::mouse(
        phase,
        position,
        (phase != PointerPhase::Move).then_some(PointerButton::Primary),
        u32::from(phase != PointerPhase::Up),
        Modifiers::empty(),
    )
}

fn key(value: &str, shift: bool) -> UiEvent {
    let mut modifiers = Modifiers::PRIMARY;
    modifiers.set(Modifiers::SHIFT, shift);
    UiEvent::key_down(value, modifiers)
}

fn opened_url(ui: &mut TreeTester<Preview>) -> String {
    ui.view_mut()
        .opened
        .pop()
        .expect("expected link activation")
}

pub(super) fn drag(source: &mut impl FrameSource, from: Point, to: Point) {
    source.handle_event(pointer(PointerPhase::Down, from));
    source.handle_event(pointer(PointerPhase::Move, to));
    source.handle_event(pointer(PointerPhase::Up, to));
}

pub(super) fn copy_all(source: &mut impl FrameSource) -> ClipboardContent {
    source.handle_event(key("a", false));
    copy(source, false)
}

#[track_caller]
pub(super) fn copy(source: &mut impl FrameSource, as_markdown: bool) -> ClipboardContent {
    let Some(ClipboardRequest::WriteContent(content)) =
        source.handle_event(key("c", as_markdown)).clipboard
    else {
        panic!("expected rich clipboard data (as_markdown = {as_markdown})");
    };
    *content
}
