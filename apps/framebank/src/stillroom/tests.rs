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
