use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Channels {
    selected: usize,
}

impl TreeView for Channels {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let labels = [
            "Stable channel",
            "Unavailable",
            "Public beta",
            "Developer beta",
            "Nightly build",
            "Release candidate with extended compatibility",
        ];
        let options = std::array::from_fn::<_, 6, _>(|index| {
            SelectOption::new(index, index, labels[index]).disabled(index == 1)
        });
        column().size_full().padding(8.).show(ui, |ui| {
            select("Channel", &mut self.selected, &options)
                .width(208.)
                .show(ui);
        });
    }
}

#[test]
fn selecting_offscreen_options_reveals_them_without_taking_focus() {
    let mut ui = TreeTester::with_viewport(Channels::default(), Size::new(180., 156.));
    ui.click("Channel");

    let snapshot = ui.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Channel", None)
        .unwrap();
    let trigger_id = trigger.id;
    let disabled = snapshot
        .node_by_role(SemanticRole::Option, "Unavailable", None)
        .unwrap()
        .id;
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Focus { target: disabled })
    );

    ui.press_key("ArrowDown");
    let snapshot = ui.semantics();
    assert_eq!(
        snapshot
            .node_by_role(SemanticRole::ComboBox, "Channel", None)
            .unwrap()
            .active_descendant,
        snapshot
            .node_by_role(SemanticRole::Option, "Public beta", None)
            .map(|node| node.id),
    );
    assert_eq!(ui.view().selected, 0);

    let label = "Release candidate with extended compatibility";
    let last = snapshot
        .node_by_role(SemanticRole::Option, label, None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: last })
    );
    ui.frame();
    let snapshot = ui.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Channel", None)
        .unwrap();
    let panel = snapshot
        .node_by_role(SemanticRole::ListBox, "Channel", None)
        .unwrap();
    let option = snapshot
        .node_by_role(SemanticRole::Option, label, None)
        .unwrap();
    assert_eq!(snapshot.focus, Some(trigger_id));
    assert_eq!(trigger.active_descendant, Some(last));
    assert!(option.bounds[2] - option.bounds[0] <= panel.bounds[2] - panel.bounds[0]);
    assert!(option.bounds[3] <= panel.bounds[3]);
    assert!(trigger.bounds[2] <= 180.);
    assert_eq!(ui.view().selected, 0);

    ui.press_key("Enter");
    let snapshot = ui.semantics();
    assert_eq!(ui.view().selected, 5);
    assert_eq!(snapshot.focus, Some(trigger_id));
    assert!(
        snapshot
            .node_by_role(SemanticRole::ListBox, "Channel", None)
            .is_none()
    );
}
