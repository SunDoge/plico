mod copy_selection;
mod document_copy;
mod inline_navigation;

use plico_markdown::{RevealUnit, Stream, ViewOptions};
use plico_renderer::{Modifiers, Point, PointerButton, PointerPhase, UiEvent};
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

fn caret<V: TreeView>(ui: &TreeTester<V>, shown: &str, byte: usize) -> Point {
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
    let mut modifiers = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    modifiers.set(Modifiers::SHIFT, shift);
    UiEvent::key_down(value, modifiers)
}

fn opened_url(ui: &mut TreeTester<Preview>) -> String {
    ui.view_mut()
        .opened
        .pop()
        .expect("expected link activation")
}
