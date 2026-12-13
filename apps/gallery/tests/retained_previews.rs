use gallery::component_preview::ComponentPreview;
use plico_tree::{Theme, TreeTester};

#[test]
fn range_thumb_accepts_accessibility_steps_without_stealing_pointer_routing() {
    use plico_renderer::{FrameSource, SemanticAction, SemanticRole};

    let preview = ComponentPreview::from_slug("slider--stepped-range").unwrap();
    let mut tester = TreeTester::new(preview.tree_view(Theme::light()));
    let thumb = |tester: &TreeTester<_>, name| {
        tester
            .semantics()
            .node_by_role(SemanticRole::Slider, name, None)
            .unwrap()
            .clone()
    };
    let high = thumb(&tester, "Price maximum");
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::Increment { target: high.id })
    );
    tester.frame();
    assert_eq!(thumb(&tester, "Price minimum").numeric_value, Some(50.));
    assert_eq!(thumb(&tester, "Price maximum").numeric_value, Some(60.));
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::Decrement { target: high.id })
    );
    tester.frame();
    assert_eq!(thumb(&tester, "Price maximum").numeric_value, Some(50.));
}
