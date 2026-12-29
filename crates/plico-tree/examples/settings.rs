//! Compact Tree declaration and completion sample.
use plico_tree::{TreeTester, prelude::*};

#[rustfmt::skip]
fn settings(ui: &mut Ui<'_>, large: bool) {
    column().gap(12.).padding(16.).show(ui, |ui| {
        text("Settings").font_size(if large { 28. } else { 20. }).show(ui);
        text("Owned builders, retained storage.").show(ui);
        button("Save").primary().show(ui);
    });
}

#[derive(Default)]
struct Demo {
    large: bool,
    purple: bool,
}

impl TreeView for Demo {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        settings(ui, self.large);
    }

    fn theme(&self) -> Theme {
        if self.purple {
            Theme {
                accent: 0x8844cc,
                ..Theme::light()
            }
        } else {
            Theme::light()
        }
    }
}

fn main() {
    let mut ui = TreeTester::new(Demo::default());
    let save = ui.expect("Save").id;
    let initial = ui.text_bounds("Settings").unwrap();
    ui.source.request_rebuild();
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);

    ui.update(|view| view.large = true);
    assert!(ui.text_bounds("Settings").unwrap().height() > initial.height());
    assert_eq!(ui.expect("Save").id, save);

    let previous = ui.scene.clone();
    ui.update(|view| view.purple = true);
    assert!(ui.settle_for(60, Duration::from_millis(16)));
    assert!(
        previous != ui.scene,
        "the primary button picked up the new accent"
    );
    assert_eq!(ui.expect("Save").id, save);
}
