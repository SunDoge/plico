//! Compact Tree declaration and completion sample.
use plico_tree::{TreeTester, prelude::*};

fn settings(ui: &mut Ui<'_>, large: bool) {
    column().gap(12.).padding(16.).show(ui, |ui| {
        text("Settings")
            .font_size(if large { 28. } else { 20. })
            .show(ui);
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
        ui.component(|ui: &mut Ui<'_>| settings(ui, self.large));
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
    let save = ui.find("Save").unwrap().id;
    let initial = ui.text_bounds("Settings").unwrap();
    ui.source.request_rebuild();
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);

    ui.source.update(|view| view.large = true);
    ui.frame();
    assert!(ui.text_bounds("Settings").unwrap().height() > initial.height());
    assert_eq!(ui.find("Save").unwrap().id, save);

    let previous = ui.scene.clone();
    ui.source.update(|view| view.purple = true);
    ui.frame();
    assert!(ui.settle_for(60, std::time::Duration::from_millis(16)));
    assert!(
        previous != ui.scene,
        "the primary button picked up the new accent"
    );
    assert_eq!(ui.find("Save").unwrap().id, save);
}
