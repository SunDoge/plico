use backend_settings::{Page, Settings};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole, TextContext};
use plico_tree::TreeSource;

fn events(source: &mut TreeSource<Settings>) -> Vec<String> {
    source
        .semantics()
        .exposed_nodes()
        .iter()
        .filter_map(|node| node.label.as_ref())
        .filter(|label| label.starts_with("Sync checkpoint "))
        .cloned()
        .collect()
}

#[test]
fn activity_sort_is_restored_by_back_navigation() {
    let mut app = Settings::default();
    app.go(Page::Activity);
    let mut source = TreeSource::new(app);
    let mut tcx = TextContext::new();
    source.build_frame(&mut tcx, 1100, 820);
    let reverse_id = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Reverse order", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target: reverse_id }));
    source.build_frame(&mut tcx, 1100, 820);
    let reversed = events(&mut source);
    assert_eq!(reversed.first().unwrap(), "Sync checkpoint 30");

    source.update(|view| view.go(Page::Preferences));
    source.build_frame(&mut tcx, 1100, 820);
    source.update(|view| {
        view.router.back();
    });
    source.build_frame(&mut tcx, 1100, 820);
    let after = events(&mut source);
    assert_eq!(after, reversed);
}
