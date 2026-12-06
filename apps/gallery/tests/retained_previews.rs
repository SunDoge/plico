use gallery::component_preview::ComponentPreview;
use plico_tree::{Theme, TreeTester};

#[test]
fn gallery_registry_mounts_migrated_previews_with_their_public_slugs() {
    for (slug, label) in [
        ("alert-dialog", "Archive project"),
        ("button", "Add one"),
        ("button--disabled", "Standard"),
        ("checkbox", "Accept the terms"),
        ("checkbox--states", "Select all files"),
        ("checkbox-group", "Mail"),
        ("decimal-input", "Amount"),
        ("editable-text", "release-notes.md"),
        ("number-input", "Copies"),
        ("range-slider", "Price minimum"),
        ("scroll", "Horizontal cards"),
        ("scroll--visibility", "Scroll viewport"),
        ("scroll--focus-ring", "Commands"),
        ("slider", "Volume"),
        ("slider--range", "Price maximum"),
        ("slider--stepped", "Volume"),
        ("slider--stepped-range", "Price minimum"),
        ("slider--vertical", "Volume"),
        ("switch", "Notifications"),
        ("switch--states", "Audit log"),
        ("text-area", "Notes"),
        ("text-input", "Project name"),
        ("text-input--states", "Workspace name"),
    ] {
        let preview = ComponentPreview::from_slug(slug).unwrap();
        let view = preview.tree_view(Theme::light()).unwrap();
        let tester = TreeTester::new(view);
        let semantics = tester.semantics();
        assert!(
            semantics.exposed_nodes().iter().any(|node| {
                node.label.as_deref() == Some(label)
                    && node.bounds[2] > node.bounds[0]
                    && node.bounds[3] > node.bounds[1]
            }),
            "{slug} must expose {label} at a visible position"
        );
    }
}

#[test]
fn an_editor_preview_centers_its_own_size_inside_local_state() {
    let preview = ComponentPreview::from_slug("text-input").unwrap();
    let tester = TreeTester::new(preview.tree_view(Theme::light()).unwrap());
    let semantics = tester.semantics();
    let input = semantics
        .node_by_role(
            plico_renderer::SemanticRole::TextInput,
            "Project name",
            None,
        )
        .unwrap();
    let [left, top, right, bottom] = input.bounds;
    assert!((right - left - 220.).abs() < 1., "{input:?}");
    assert!((right + left - 800.).abs() < 1., "{input:?}");
    assert!((top + bottom - 600.).abs() < 1., "{input:?}");
    assert!(bottom - top < 60., "{input:?}");
}

#[test]
fn range_thumb_accepts_accessibility_steps_without_stealing_pointer_routing() {
    use plico_renderer::{FrameSource, SemanticAction, SemanticRole};

    let preview = ComponentPreview::from_slug("slider--stepped-range").unwrap();
    let mut tester = TreeTester::new(preview.tree_view(Theme::light()).unwrap());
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
