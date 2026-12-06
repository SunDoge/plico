use gallery::component_preview::ComponentPreview;
use plico_tree::{Theme, TreeTester};

#[test]
fn gallery_registry_mounts_migrated_previews_with_their_public_slugs() {
    for (slug, label) in [
        ("checkbox", "Accept the terms"),
        ("decimal-input", "Amount"),
        ("editable-text", "release-notes.md"),
        ("number-input", "Copies"),
        ("slider", "Volume"),
        ("slider--stepped", "Volume"),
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
