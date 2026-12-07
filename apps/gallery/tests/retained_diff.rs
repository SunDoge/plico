use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole, SemanticToggleState};
use plico_tree::{Size, TreeTester};

fn diff_viewer() -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::DiffViewer);
    TreeTester::with_viewport(view, Size::new(1120., 740.))
}

#[test]
fn retained_diff_reveals_context_and_handles_selection_and_review() {
    let mut test = diff_viewer();
    assert!(test.has_text("  let timeout = config.timeout;"));
    assert!(!test.has_text("This route remains unchanged."));
    let gap = test
        .semantics()
        .nodes
        .iter()
        .find_map(|node| {
            let label = node.label.as_deref()?;
            (node.role == SemanticRole::Button && label.ends_with(" unchanged lines"))
                .then_some(node.id)
        })
        .expect("folded range");
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: gap })
    );
    test.frame();
    assert!(test.has_text("This route remains unchanged."));

    let line = test.find("Old line 5").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: line })
    );
    test.frame();
    assert!(test.has_text("Old lines 5–5"));
    let resolve = test.find("Resolve note").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: resolve })
    );
    test.frame();
    assert!(!test.has_text("Review the route checks before changing the timeout."));
    assert!(test.has_text("  let response = fetch(config.url);"));
    test.click_button("Keep");
    assert!(!test.has_text("  let response = fetch(config.url);"));
}

#[test]
fn retained_diff_can_switch_layout_and_wrap() {
    let mut test = diff_viewer();
    assert!(test.has_text("  let timeout = config.timeout;"));
    let wrap = test.find("Wrap lines").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: wrap })
    );
    test.frame();
    assert_eq!(
        test.find("Wrap lines").unwrap().states.checked,
        Some(SemanticToggleState::On)
    );

    let unified = test.find("Unified").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: unified })
    );
    test.frame();
    assert_eq!(test.find("Unified").unwrap().states.selected, Some(true));
    assert!(test.has_text("  let timeout = config.timeout;"));
}
