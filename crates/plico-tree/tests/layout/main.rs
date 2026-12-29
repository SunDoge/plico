//! Common start-aligned host for Flex and Grid geometry contracts.
use plico_tree::testing::prelude::*;

mod flex;
mod grid;

struct Layout {
    content: fn(&mut Ui<'_>, bool),
    changed: bool,
}

impl TreeView for Layout {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| (self.content)(ui, self.changed));
    }
}

fn fixture(content: fn(&mut Ui<'_>, bool)) -> TreeTester<Layout> {
    TreeTester::with_viewport(
        Layout {
            content,
            changed: false,
        },
        (400., 300.),
    )
}

fn bounds(ui: &TreeTester<Layout>, label: &str) -> [f32; 4] {
    ui.expect(label).bounds
}
