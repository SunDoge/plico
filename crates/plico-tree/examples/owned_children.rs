//! Owned builders compose conditional and keyed children with ordinary Rust closures.
use plico_tree::{TreeTester, prelude::*};

#[rustfmt::skip]
fn settings(ui: &mut Ui<'_>, expanded: bool, order: &[u32], count: &mut usize) {
    let title = "Settings";
    column().gap(16.).padding(20.).show(ui, |ui| {
        text(title).font_size(24.).weight(650).show(ui);
        if expanded {
            row().gap(8.).show(ui, |inner| {
                button("Optional").show(inner);
                text("Nested").font_size(14.).show(inner);
            });
        }
        for &id in order {
            row().key(id).gap(8.).show(ui, |inner| {
                fmt!("Item {id}").show(inner);
            });
        }
        row().gap(8.).show(ui, |inner| {
            button("Save").primary().show(inner); // Stay with the action.
            button("Cancel").ghost().show(inner);
        });
        if button("Increment").show(ui).clicked() {
            *count += 1;
        }
        match expanded {
            true => text("Expanded").show(ui),
            false => text("Compact").show(ui),
        }
    });
}

struct Demo {
    expanded: bool,
    order: [u32; 3],
    count: usize,
}

impl TreeView for Demo {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        ui.component(|ui: &mut Ui<'_>| settings(ui, self.expanded, &self.order, &mut self.count));
    }
}

fn main() {
    let mut ui = TreeTester::new(Demo {
        expanded: true,
        order: [1, 2, 3],
        count: 0,
    });
    let save = ui.find("Save").unwrap().id;
    let ids = [1, 2, 3].map(|id| ui.find(&format!("Item {id}")).unwrap().id);
    let initial = ui.semantics();
    ui.source.request_rebuild();
    ui.frame();
    assert_eq!(ui.source.tree.last_created_nodes(), 0);
    assert_eq!(ui.semantics().nodes, initial.nodes);

    ui.source.update(|app| {
        app.expanded = false;
        app.order.reverse();
    });
    ui.frame();
    assert!(!ui.has_text("Optional"));
    assert!(ui.has_text("Compact"));
    assert_eq!(ui.find("Save").unwrap().id, save);
    assert_eq!(
        [1, 2, 3].map(|id| ui.find(&format!("Item {id}")).unwrap().id),
        ids
    );
    assert!(ui.text_bounds("Item 3").unwrap().y0 < ui.text_bounds("Item 1").unwrap().y0);

    ui.click("Increment");
    assert_eq!(ui.view().count, 1);
    println!("Conditional children, keyed order and input passed.");
}
