use std::time::Duration;

use gallery::{Page, mines::Status, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
    SemanticAction, SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester};

fn page() -> TreeTester<RetainedGallery> {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Mines);
    TreeTester::with_viewport(gallery, Size::new(1120., 820.))
}

fn key(ui: &mut TreeTester<RetainedGallery>, key: &str) {
    let event = UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, Modifiers::empty()));
    ui.source.dispatch(&mut ui.text, event);
    ui.frame();
}

fn tile(ui: &TreeTester<RetainedGallery>, label: &str) -> plico_renderer::SemanticNode {
    ui.semantics()
        .node_by_role(SemanticRole::Button, label, None)
        .unwrap()
        .clone()
}

fn right(
    ui: &mut TreeTester<RetainedGallery>,
    phase: PointerPhase,
    [left, top, right, bottom]: [f32; 4],
) {
    let event = UiEvent::Pointer(PointerEvent {
        phase,
        button: Some(PointerButton::Secondary),
        position: Point {
            x: f64::from((left + right) / 2.),
            y: f64::from((top + bottom) / 2.),
        },
        buttons: if phase == PointerPhase::Down { 2 } else { 0 },
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    });
    ui.source.dispatch(&mut ui.text, event);
    ui.frame();
}

#[test]
fn preset_secondary_click_and_keyboard_play_reach_the_game_model() {
    let mut ui = page();
    ui.click_button("Easy");
    assert_eq!(
        (
            ui.view().mines.columns,
            ui.view().mines.rows,
            ui.view().mines.mine_count
        ),
        (9, 9, 10)
    );
    let center = tile(&ui, "Row 5, column 5: hidden");
    let other = tile(&ui, "Row 5, column 6: hidden");
    right(&mut ui, PointerPhase::Down, center.bounds);
    right(&mut ui, PointerPhase::Up, other.bounds);
    assert_eq!(ui.view().mines.flags(), 0);
    right(&mut ui, PointerPhase::Down, center.bounds);
    right(&mut ui, PointerPhase::Up, center.bounds);
    assert!(ui.view().mines.cells[40].flagged);
    assert_eq!(ui.view().mines.status, Status::Ready);
    let flagged = tile(&ui, "Row 5, column 5: flagged");
    assert_eq!(flagged.id, center.id);

    key(&mut ui, "ArrowRight");
    key(&mut ui, "Enter");
    assert!(ui.view().mines.cells[1].open);
    assert_eq!(ui.view().mines.status, Status::Running);
    key(&mut ui, "r");
    assert_eq!(ui.view().mines.flags(), 0);
    key(&mut ui, "Escape");
    assert!(!ui.view().mines.playing);
}

#[test]
fn input_fields_follow_numeric_editing_navigation_and_submission() {
    let mut ui = page();
    let id = ui
        .semantics()
        .node_by_role(SemanticRole::TextInput, "COLUMNS", None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: id })
    );
    key(&mut ui, "Home");
    key(&mut ui, "Delete");
    key(&mut ui, "Delete");
    ui.source
        .dispatch(&mut ui.text, UiEvent::TextInput("9".into()));
    ui.frame();
    assert_eq!(ui.view().mines.columns, 9);
    key(&mut ui, "ArrowUp");
    assert_eq!(ui.view().mines.columns, 10);
    key(&mut ui, "Enter");
    assert!(ui.view().mines.playing);
}

#[test]
fn win_reveals_the_result_and_settles_animation() {
    let mut ui = page();
    ui.source.update(|view| view.mines.configure(9, 9, 0));
    ui.frame();
    ui.click_button("Row 5, column 5: hidden");
    assert_eq!(ui.view().mines.status, Status::Won);
    assert!(ui.frame_pending());
    assert!(!ui.has_text("Field cleared"));
    ui.advance(Duration::from_secs(3));
    assert!(ui.has_text("Field cleared"));
    assert!(ui.settle_for(12, Duration::from_millis(25)));
    ui.click_button("Play again");
    assert_eq!(ui.view().mines.status, Status::Ready);
}

#[test]
fn reveal_wave_keeps_tile_identity_and_does_not_run_layout() {
    let clock = plico::VirtualClock::default();
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::Mines);
    view.mines.configure(30, 16, 99);
    let mut source = plico_tree::TreeSource::with_clock(view, clock.clone());
    let mut text = plico_renderer::TextContext::new();
    let mut scene = plico_renderer::Scene::new();
    let mut frame = |source: &mut plico_tree::TreeSource<_>| {
        source
            .render_frame(&mut scene, &mut text, (1120, 820), 1.)
            .unwrap();
    };
    frame(&mut source);
    let before = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Row 9, column 16: hidden", None)
        .unwrap()
        .clone();
    assert!(source.handle_semantic_action(SemanticAction::Click { target: before.id }));
    frame(&mut source);
    let revealed = source
        .semantics()
        .node_by_role(
            SemanticRole::Button,
            "Row 9, column 16: 0 adjacent mines",
            None,
        )
        .unwrap()
        .clone();
    assert_eq!(before.id, revealed.id);
    assert_eq!(before.bounds, revealed.bounds);
    for tick in 1..40 {
        clock.advance(Duration::from_millis(17)).unwrap();
        frame(&mut source);
        assert_eq!(source.tree.last_layout_runs(), 0, "reveal tick {tick}");
    }
}
