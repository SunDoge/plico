use plico_example_icons as icons;
use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Demo {
    clicks: usize,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).gap(8.).show(ui, |ui| {
            let save = button_base("Save").padding(8.).show_children(ui, |ui| {
                row().gap(6.).show(ui, |ui| {
                    icon(&icons::SAVE).show(ui);
                    text("Save file").show(ui);
                });
            });
            if save.response.clicked() {
                self.clicks += 1;
            }
            button("")
                .icon(&icons::SETTINGS)
                .aria_label("Settings")
                .show(ui);
            button_base("Locked")
                .disabled(true)
                .show_children(ui, |ui| {
                    row().gap(6.).show(ui, |ui| {
                        icon(&icons::LOCK).show(ui);
                        text("Locked").show(ui);
                    });
                });
        });
    }
}

#[test]
fn composite_buttons_expose_names_and_route_activation_to_parent() {
    let mut test = TreeTester::new(Demo::default());
    let snapshot = test.semantics();
    let save = snapshot
        .node_by_role(SemanticRole::Button, "Save", None)
        .unwrap();
    assert!(!save.disabled);
    assert!(
        snapshot
            .node_by_role(SemanticRole::Button, "Settings", None)
            .is_some()
    );
    let locked = snapshot
        .node_by_role(SemanticRole::Button, "Locked", None)
        .unwrap();
    assert!(locked.disabled);
    assert!(
        !test
            .source
            .handle_semantic_action(SemanticAction::Click { target: locked.id })
    );

    let text = test.text_bounds("Save file").unwrap().center();
    test.click_point(text.x as f32, text.y as f32);
    assert_eq!(test.view().clicks, 1);
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: save.id })
    );
    test.frame();
    assert_eq!(test.view().clicks, 2);
}
