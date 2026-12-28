use backend_settings::{Page, Settings};
use plico_tree::testing::prelude::*;

fn events(source: &TreeTester<Settings>) -> Vec<String> {
    source
        .semantics()
        .exposed()
        .filter_map(|node| node.label.as_ref())
        .filter(|label| label.starts_with("Sync checkpoint "))
        .cloned()
        .collect()
}

#[test]
fn activity_sort_is_restored_by_back_navigation() {
    let mut app = Settings::default();
    app.go(Page::Activity);
    let mut source = TreeTester::with_viewport(app, (1100., 820.));
    source.activate(SemanticRole::Button, "Reverse order");
    let reversed = events(&source);
    assert_eq!(reversed.first().unwrap(), "Sync checkpoint 30");

    source.update(|view| view.go(Page::Preferences));
    source.update(|view| {
        view.router.back();
    });
    let after = events(&source);
    assert_eq!(after, reversed);
}
