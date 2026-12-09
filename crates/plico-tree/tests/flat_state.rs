use std::cell::Cell;
use std::rc::Rc;

use plico_tree::{Tree, TreeTester, prelude::*};

#[test]
fn unchanged_state_does_not_request_another_declaration() {
    let mut tree = Tree::new();
    tree.declare(|ui| {
        let state = ui.state(|| 7);
        assert!(!state.set(7));
        assert!(!state.edit(|value| {
            assert_eq!(*value, 7);
            false
        }));
    });
    assert!(!tree.declaration_requested());
}

fn counter(name: &str) -> impl Component<Response = ()> + '_ {
    component_view(move |ui: &mut Ui<'_>| {
        let count = ui.state(|| 0);
        let current = count.get();
        if button(format!("{name}: {current}")).show(ui).clicked() {
            count.set(current + 1);
        }
    })
}

struct List(Vec<&'static str>);

impl TreeView for List {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            for &name in &self.0 {
                row().key(name).show(ui, |ui| counter(name).show(ui));
            }
        });
    }
}

#[test]
fn counter_rebuilds_and_keeps_its_state_when_rows_move() {
    let mut test = TreeTester::new(List(vec!["A", "B"]));
    assert_eq!(test.source.tree.last_created_nodes(), 5);
    test.click_button("B: 0");
    let b = test.find("B: 1").unwrap().id;
    assert!(test.has_text("A: 0"));

    test.source.update(|list| list.0.swap(0, 1));
    test.frame();
    assert_eq!(test.find("B: 1").unwrap().id, b);
    assert!(test.has_text("A: 0"));

    test.source
        .update(|list| list.0.retain(|name| *name != "B"));
    test.frame();
    assert!(!test.has_text("B: 1"));
    test.source.update(|list| list.0.push("B"));
    test.frame();
    assert!(test.has_text("B: 0"));
}

struct Editor;

impl TreeView for Editor {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            let draft = ui.state(String::new);
            ui.memo((), |ui| {
                fmt!("Draft: {}", draft.read()).show(ui);
            });
            draft.edit(|value| text_input("Name", value).show(ui).changed());
        });
    }
}

#[test]
fn text_input_updates_a_readout_declared_before_the_editor() {
    let mut test = TreeTester::new(Editor);
    test.click("Name");
    test.type_text("Plico");
    assert!(test.has_text("Draft: Plico"));
    assert!(!test.frame_pending());
}

struct Tracked(Rc<Cell<usize>>);

impl Drop for Tracked {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[derive(Default)]
struct Mounted {
    visible: bool,
    extra: bool,
    initializations: usize,
    drops: Rc<Cell<usize>>,
}

impl TreeView for Mounted {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.extra {
            let extra = ui.state(|| 2);
            assert_eq!(extra.get(), 2);
        }
        if self.visible {
            let _state = ui.state(|| {
                self.initializations += 1;
                Tracked(Rc::clone(&self.drops))
            });
        }
    }
}

#[test]
fn a_conditional_sibling_does_not_shift_state_and_unmount_releases_its_value() {
    let mut test = TreeTester::new(Mounted {
        visible: true,
        ..Default::default()
    });
    test.source.update(|view| view.extra = true);
    test.frame();
    assert_eq!(test.view().initializations, 1);
    assert_eq!(test.view().drops.get(), 0);

    test.source.update(|view| view.visible = false);
    test.frame();
    assert_eq!(test.view().drops.get(), 1);
}
