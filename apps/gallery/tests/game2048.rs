use std::time::Duration;

use gallery::{
    Page,
    game2048::{Direction, Game},
    retained_gallery::{RetainedGallery, ScenarioState},
};
use plico::{Color, VirtualClock, drawing::Shape};
use plico_renderer::{FrameSource, PaintCommand, Scene, SemanticAction, TextContext};
use plico_renderer::{KeyEvent, KeyPhase, Modifiers, SemanticRole, UiEvent};
use plico_tree::{Size, TreeSource, TreeTester};

fn game_view(game: Game) -> RetainedGallery {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Game2048);
    gallery.game2048 = game;
    gallery
}

fn key(value: &str) -> UiEvent {
    UiEvent::Key(KeyEvent::logical(KeyPhase::Down, value, Modifiers::empty()))
}

#[test]
fn keyboard_slide_preserves_tile_identity_and_settles() {
    let game = Game::from_cells([[0, 0, 0, 8], [0; 4], [0; 4], [0; 4]]);
    let mut ui = TreeTester::with_viewport(game_view(game), Size::new(1120., 820.));
    ui.advance(Duration::from_secs(1));

    let read = |ui: &TreeTester<RetainedGallery>| {
        let snapshot = ui.semantics();
        let tile = snapshot
            .node_by_role(SemanticRole::Label, "8", None)
            .unwrap();
        (tile.id, tile.bounds[0])
    };
    let (id, resting) = read(&ui);
    assert!(ui.source.dispatch(&mut ui.text, key("ArrowLeft")).handled);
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

    ui.frame();
    assert_eq!(ui.source.tree.last_created_nodes(), 0);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 0);
}

fn assert_board_fits(scene: &Scene, theme: &plico_tree::Theme, viewport_width: f64) {
    let board = plico_tree::style::resolve_color(theme, Color::Literal(0xbbada0));
    let scene = scene.flattened();
    let mut found = false;
    for command in &scene.commands {
        let PaintCommand::Fill {
            brush: peniko::Brush::Solid(color),
            shape,
            transform,
            ..
        } = command
        else {
            continue;
        };
        if *color != board {
            continue;
        }
        let rect = transform.transform_rect_bbox(shape.bounding_box());
        assert!(rect.x0 >= 164. && rect.x1 <= viewport_width, "{rect:?}");
        found |= (rect.width() - 340.).abs() < 0.1 && (rect.height() - 340.).abs() < 0.1;
    }
    assert!(found, "expected a 340 DIP board");
}

#[test]
fn buttons_move_and_restart_the_game_at_minimum_width() {
    let mut game = Game::from_cells([[0, 0, 0, 0], [8, 0, 0, 0], [0; 4], [0; 4]]);
    game.score = 128;
    game.best = 512;
    let mut ui = TreeTester::with_viewport(game_view(game), Size::new(640., 740.));
    ui.click_button("→");
    assert_eq!(ui.view().game2048.cells()[1][3], 8);
    assert_board_fits(&ui.scene, ui.source.tree.theme(), 640.);

    ui.click_button("New game");
    assert_eq!(ui.view().game2048.tiles.len(), 2);
    assert_eq!(ui.view().game2048.score, 0);
    assert_eq!(ui.view().game2048.best, 512);

    ui.source
        .update(|view| view.shell.navigation.go(Page::Controls));
    ui.frame();
    let before = ui.view().game2048.clone();
    ui.press_key("ArrowLeft");
    assert_eq!(before.cells(), ui.view().game2048.cells());
    assert_eq!(before.score, ui.view().game2048.score);
}

#[test]
fn game_over_and_win_show_actions_after_motion() {
    for (cells, message) in [
        (
            [[2, 4, 2, 4], [4, 2, 4, 2], [2, 4, 2, 4], [4, 2, 4, 2]],
            "Game over!",
        ),
        ([[1024, 1024, 0, 0], [0; 4], [0; 4], [0; 4]], "You win!"),
    ] {
        let mut game = Game::from_cells(cells);
        if !game.over {
            assert!(game.move_dir(Direction::Left));
        }
        let mut ui = TreeTester::with_viewport(game_view(game), Size::new(920., 820.));
        assert!(ui.find("Try again").is_none());
        ui.advance(Duration::from_secs(1));
        assert!(ui.has_text(message));
        if !ui.view().game2048.over {
            ui.click_button("Keep going");
            assert!(!ui.view().game2048.terminated());
            assert!(!ui.has_text(message));
        } else {
            ui.click_button("Try again");
            assert_eq!(ui.view().game2048.tiles.len(), 2);
            assert!(!ui.view().game2048.terminated());
        }
    }
}

#[test]
fn scenario_uses_the_injected_key_time_and_keeps_the_serialized_game() {
    let game = Game::from_cells([[2, 2, 4, 0], [0; 4], [0; 4], [0; 4]]);
    let encode = |game: &Game| {
        serde_json::from_value::<ScenarioState>(serde_json::json!({
            "router": { "current": "Game2048" },
            "game2048": game,
        }))
        .unwrap()
        .gallery()
    };
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(encode(&game), clock.clone());
    source.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    source
        .render_frame(&mut scene, &mut text, (640, 740), 1.)
        .unwrap();
    clock.set(Duration::from_secs(10)).unwrap();
    // Deliver the key after ten seconds of idleness, without painting first.
    assert!(source.handle_event(key("ArrowLeft")).handled);
    source
        .render_frame(&mut scene, &mut text, (640, 740), 1.)
        .unwrap();
    let moved = &source.view().game2048;
    assert_eq!(moved.cells()[0][..2], [4, 4]);
    assert_eq!(moved.score, 4);
    assert_eq!(moved.time, Duration::from_secs(10));
    assert!(
        source.has_anim(),
        "a key delivered after idle must start a new animation"
    );
    assert_board_fits(&scene, source.tree.theme(), 640.);

    let state = encode(moved);
    let mut restored = TreeSource::with_clock(state, clock.clone());
    clock.set(Duration::from_millis(10600)).unwrap();
    restored
        .render_frame(&mut scene, &mut text, (640, 740), 1.)
        .unwrap();
    assert!(!restored.has_anim());
    assert_eq!(restored.view().game2048.cells(), moved.cells());
    assert_eq!(restored.view().game2048.best, moved.best);

    restored.set_semantics_enabled(true);
    let target = restored
        .semantics()
        .node_by_role(SemanticRole::Button, "→", None)
        .unwrap()
        .id;
    clock.set(Duration::from_secs(20)).unwrap();
    assert!(restored.handle_semantic_action(SemanticAction::Click { target }));
    restored
        .render_frame(&mut scene, &mut text, (640, 740), 1.)
        .unwrap();
    assert!(
        restored.has_anim(),
        "a button pressed after idle must start a new animation"
    );

    assert!(restored.handle_event(key("r")).handled);
    restored
        .render_frame(&mut scene, &mut text, (640, 740), 1.)
        .unwrap();
    assert_eq!(restored.view().game2048.tiles.len(), 2);
    assert_eq!(restored.view().game2048.score, 0);
}
