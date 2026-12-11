use gallery::retained_gallery::{RetainedGallery, ScenarioState};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester};
use serde_json::json;

fn workspace() -> TreeTester<RetainedGallery> {
    TreeTester::with_viewport(RetainedGallery::default(), Size::new(920., 820.))
}

#[test]
fn workspace_preserves_drafts_across_selection_and_commits_or_resets_explicitly() {
    let mut ui = workspace();
    let id = ui
        .semantics()
        .node_by_role(SemanticRole::Button, "Save changes", None)
        .unwrap()
        .id;
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target: id })
    );
    ui.click("Project notifications");
    assert!(!ui.view().workspace.projects[0].draft.notifications);
    ui.click("Docs");
    assert_eq!(ui.view().workspace.selected, 2);
    assert!(ui.view().workspace.projects[1].draft.notifications);
    ui.click("Plico");
    assert!(!ui.view().workspace.projects[0].draft.notifications);

    let state =
        serde_json::from_value::<ScenarioState>(json!({ "workspace": ui.view().workspace }))
            .unwrap();
    let mut restored = TreeTester::with_viewport(state.gallery(), Size::new(920., 820.));
    assert_eq!(restored.view().workspace, ui.view().workspace);
    assert!(restored.view().workspace.projects[0].saved.notifications);
    restored.click("Save changes");
    assert!(!restored.view().workspace.projects[0].saved.notifications);

    ui.click("Save changes");
    assert!(!ui.view().workspace.projects[0].saved.notifications);
    ui.click("Save automatically");
    ui.click("Reset changes");
    assert!(!ui.view().workspace.projects[0].draft.autosave);
}

#[test]
fn workspace_archive_empty_state_and_restore_keep_project_data() {
    let mut ui = workspace();
    ui.click("Project notifications");
    ui.click("Save changes");
    for _ in 0..3 {
        ui.click("Archive project");
    }
    assert_eq!(ui.view().workspace.selected, 0);
    assert!(
        ui.view()
            .workspace
            .projects
            .iter()
            .all(|project| project.archived)
    );
    assert!(ui.has_text("No active projects"));
    ui.click("Restore projects");
    assert_eq!(ui.view().workspace.selected, 1);
    assert!(
        ui.view()
            .workspace
            .projects
            .iter()
            .all(|project| !project.archived)
    );
    assert!(!ui.view().workspace.projects[0].saved.notifications);
}

#[test]
fn theme_density_changes_shared_widget_geometry_and_stabilizes() {
    let mut ui = workspace();
    let height = |ui: &TreeTester<RetainedGallery>| {
        let [_, top, _, bottom] = ui.find("Save changes").unwrap().bounds;
        bottom - top
    };
    let initial = height(&ui);
    ui.click("Compact");
    assert_eq!(ui.source.tree.theme().metrics, plico::Metrics::compact());
    assert!(height(&ui) < initial);
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
}
