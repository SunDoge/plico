use super::*;
use plico_tree::{Size, TreeTester};

#[test]
fn stillroom_opens_toggles_immersive_and_returns_to_wall() {
    let assets = crate::media::samples().unwrap();
    let mut t = TreeTester::with_viewport(
        Library::new(assets, false, Design::Stillroom),
        Size::new(1280., 850.),
    );
    assert!(t.view().selected.is_none());
    t.click("Quiet elevations");
    assert_eq!(t.view().selected, Some(1));
    assert!(!t.view().stillroom.immersive);

    let node = t.find("Toggle immersive zoom").unwrap();
    assert!(
        node.bounds[2] > node.bounds[0] && node.bounds[3] > node.bounds[1],
        "expected non-empty bounds, got {:?}",
        node.bounds
    );
    t.click("Toggle immersive zoom");
    assert!(t.view().stillroom.immersive);

    t.click("Wall");
    assert!(t.view().selected.is_none());
    assert!(!t.view().stillroom.immersive);
}

#[test]
fn framebank_filters_favorites_and_inspects_assets() {
    let assets = crate::media::samples().unwrap();
    let mut t = TreeTester::with_viewport(
        Library::new(assets, false, Design::Framebank),
        Size::new(1280., 850.),
    );
    t.click("Quiet elevations");
    assert_eq!(t.view().selected, Some(1));
    assert!(t.has_text("FILE DETAILS"));
    t.click("Add to favorites");
    assert!(t.view().assets[0].favorite);
    t.click("Library");
    assert!(t.view().selected.is_none());
}

#[test]
fn framebank_pan_buttons_move_the_zoomed_photo_and_reset_restores_fit() {
    use plico_tree::widgets::ImageAssetWidget;

    let assets = crate::media::samples().unwrap();
    let mut library = Library::new(assets, false, Design::Framebank);
    library.select(1);
    let mut t = TreeTester::with_viewport(library, Size::new(1280., 850.));
    let photo = t
        .source
        .tree
        .find_widget::<ImageAssetWidget>(|_| true)
        .unwrap();
    let fit = t.source.tree.rect_of(photo).unwrap();

    for _ in 0..3 {
        t.click("Zoom in");
    }
    let zoomed = t.source.tree.rect_of(photo).unwrap();
    assert!(zoomed.width() > fit.width());

    t.click("Pan right");
    let right = t.source.tree.rect_of(photo).unwrap();
    assert!(right.x0 < zoomed.x0);
    assert!((right.width() - zoomed.width()).abs() < 1e-3);

    t.click("Pan left");
    let centered = t.source.tree.rect_of(photo).unwrap();
    assert!((centered.x0 - zoomed.x0).abs() < 1e-3);

    t.click("Reset zoom to fit");
    assert_eq!(t.source.tree.rect_of(photo), Some(fit));
    assert!(t.find("Pan right").is_none());
}
