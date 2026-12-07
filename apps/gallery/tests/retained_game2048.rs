use std::time::Duration;

use gallery::{Page, game2048::Game, retained_gallery::RetainedGallery};
use plico_renderer::{KeyEvent, KeyPhase, Modifiers, SemanticRole, UiEvent};
use plico_tree::TreeTester;

#[test]
fn keyboard_slide_preserves_tile_identity_and_settles() {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Game2048);
    gallery.game2048 = Game::from_cells([[0, 0, 0, 8], [0; 4], [0; 4], [0; 4]]);
    let mut ui = TreeTester::new(gallery);
    ui.resize(1120, 820);
    ui.advance(Duration::from_secs(1));

    let read = |ui: &TreeTester<RetainedGallery>| {
        let snapshot = ui.semantics();
        let tile = snapshot
            .node_by_role(SemanticRole::Label, "8", None)
            .unwrap();
        (tile.id, tile.bounds[0])
    };
    let (id, resting) = read(&ui);
    let event = UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "ArrowLeft",
        Modifiers::empty(),
    ));
    assert!(ui.source.dispatch(&mut ui.text, event).handled);
    ui.frame();
    assert_eq!(ui.source.view().game2048.cells()[0][0], 8);
    assert_eq!(read(&ui), (id, resting));

    ui.advance(Duration::from_millis(50));
    let (middle_id, middle) = read(&ui);
    assert_eq!(middle_id, id);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.advance(Duration::from_millis(550));
    let (end_id, end) = read(&ui);
    assert_eq!(end_id, id);
    assert!(resting > middle && middle > end);
    assert!(!ui.frame_pending());

    ui.click_button("New game");
    assert_eq!(ui.source.view().game2048.score, 0);
    assert_eq!(ui.source.view().game2048.tiles.len(), 2);
}
