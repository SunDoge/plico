use gallery::{Page, retained_gallery::RetainedGallery};
use plico_tree::{Size, TreeTester};

#[test]
fn gallery_routes_fit_minimum_and_regular_windows_with_large_text() {
    fn check(
        tree: &plico_tree::Tree,
        id: plico_tree::NodeId,
        clip: Option<plico::drawing::Rect>,
        size: Size,
        page: Page,
    ) {
        let widget = tree.mounted_widget(id).unwrap();
        let clip = if widget.is_overlay() { None } else { clip };
        let Some(rect) = tree.rect_of(id) else { return };
        assert!(rect.is_finite(), "{id:?}: invalid layout {rect:?}");
        let visible = clip.map_or(rect, |clip| clip.intersect(rect));
        if visible.width() > 0. && visible.height() > 0. {
            assert!(
                visible.x0 >= -0.5
                    && visible.y0 >= -0.5
                    && visible.x1 <= f64::from(size.width) + 0.5
                    && visible.y1 <= f64::from(size.height) + 0.5,
                "{page:?} {id:?}: {visible:?} escaped {size:?}"
            );
        }
        let child_clip = if widget.clips_children() {
            Some(visible)
        } else {
            clip
        };
        for child in tree.mounted_children(id) {
            check(tree, child, child_clip, size, page);
        }
    }

    for width in [640., 920., 1120.] {
        for (page, control) in [
            (Page::Workspace, "Save changes"),
            (Page::Layout, "Animate layout"),
            (Page::Controls, "Increment"),
            (Page::Motion, "Motion studies"),
            (Page::Lists, "Swap rows 2 and 3"),
            (Page::DataTable, "Filter projects"),
            (Page::TreeView, "Expand all"),
        ] {
            let size = Size::new(width, 740.);
            let mut gallery = RetainedGallery::default();
            gallery.shell.large = true;
            gallery.shell.navigation.go(page);
            let tester = TreeTester::with_viewport(gallery, size);
            assert!(
                tester.find(control).is_some(),
                "{page:?}: missing {control}"
            );
            let tree = &tester.source.tree;
            check(tree, tree.root(), None, size, page);
        }
    }
}
