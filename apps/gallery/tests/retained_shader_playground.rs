use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    Modifiers, PaintCommand, Point, PointerButton, PointerEvent, PointerPhase, UiEvent,
};
use plico_tree::TreeTester;

fn playground() -> TreeTester<RetainedGallery> {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::ShaderPlayground);
    let mut tester = TreeTester::new(gallery);
    tester.resize(1120, 820);
    tester
}

fn uniforms(tester: &TreeTester<RetainedGallery>) -> [f32; 260] {
    let effects: Vec<_> = tester
        .scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Shader { effect, .. } => Some(effect.uniform_words()),
            _ => None,
        })
        .collect();
    assert_eq!(effects.len(), 1, "only the selected study draws a shader");
    effects[0]
}

#[test]
fn switches_studies_and_stops_the_shader_clock_when_paused() {
    let mut tester = playground();
    tester.advance(Duration::from_millis(600));
    assert!(uniforms(&tester)[2] >= 0.6);
    tester.click_button("Pause");
    let elapsed = uniforms(&tester)[2];
    tester.advance(Duration::from_secs(1));
    assert_eq!(uniforms(&tester)[2], elapsed);
    for study in [
        "Fluid dots",
        "Liquid lens",
        "Edge light",
        "Art glass",
        "Voice wave",
    ] {
        tester.click_button(study);
        assert_eq!(uniforms(&tester)[2], 0.);
    }
    tester.click_button("Play");
    tester.advance(Duration::from_millis(300));
    assert!(uniforms(&tester)[2] > 0.);
}

#[test]
fn liquid_search_follows_pointer_then_springs_open_and_accepts_text() {
    let mut tester = playground();
    tester.click_button("Liquid search");
    assert!(tester.find("Search").is_none());
    let bounds = tester.find("Pull liquid drop").unwrap().bounds;
    let x = (bounds[0] + bounds[2]) * 0.5;
    let y = bounds[1] + 32.;
    let dispatch = |tester: &mut TreeTester<RetainedGallery>, phase, offset, buttons| {
        let event = UiEvent::Pointer(PointerEvent {
            phase,
            position: Point {
                x: f64::from(x),
                y: f64::from(y + offset),
            },
            button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            buttons,
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        });
        assert!(tester.source.dispatch(&mut tester.text, event).handled);
        tester.frame();
    };

    let origin = uniforms(&tester)[5];
    dispatch(&mut tester, PointerPhase::Down, 0., 1);
    dispatch(&mut tester, PointerPhase::Move, 160., 1);
    let dragged = uniforms(&tester)[5];
    assert!((dragged - origin - 0.4).abs() < 0.001);
    dispatch(&mut tester, PointerPhase::Cancel, 160., 0);
    tester.advance(Duration::from_secs(1));
    assert!((uniforms(&tester)[5] - origin).abs() < 0.001);

    dispatch(&mut tester, PointerPhase::Down, 0., 1);
    dispatch(&mut tester, PointerPhase::Move, 160., 1);
    dispatch(&mut tester, PointerPhase::Up, 160., 0);
    assert_eq!(uniforms(&tester)[5], dragged);
    assert!(tester.frame_pending());
    tester.advance(Duration::from_secs(1));
    assert!((uniforms(&tester)[5] - 0.675).abs() < 0.001);
    tester.focus_input("Search");
    tester.type_text("glass");
    assert_eq!(
        tester.find("Search").unwrap().value.as_deref(),
        Some("glass")
    );
}

#[test]
fn release_waits_for_the_spring_and_preserves_the_query_when_reattached() {
    let mut tester = playground();
    tester.click_button("Liquid search");
    assert!(tester.find("Search").is_none());
    tester.click_button("Release drop");
    assert!(
        tester.find("Search").is_none(),
        "field cannot jump ahead of the glass"
    );
    tester.advance(Duration::from_millis(160));
    assert!(tester.find("Search").is_none());
    tester.advance(Duration::from_secs(3));
    tester.focus_input("Search");
    tester.type_text("Plico");

    tester.click_button("Attach drop");
    tester.advance(Duration::from_secs(3));
    assert!(tester.find("Search").is_none());
    tester.click_button("Pause");
    tester.click_button("Release drop");
    assert_eq!(
        tester.find("Search").unwrap().value.as_deref(),
        Some("Plico")
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn cursor_lens_follows_the_pointer_and_stays_enabled_across_pages() {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::BlackHole);
    let mut tester = TreeTester::new(gallery);
    assert!(tester.has_text("Overlay off"));
    tester.click_toggle("Gravitational lens");
    assert!(tester.has_text("Overlay on"));

    for (x, y) in [(410., 260.), (520., 300.)] {
        let event = UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Move,
            position: Point { x, y },
            button: None,
            buttons: 0,
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        });
        tester.source.dispatch(&mut tester.text, event);
        tester.frame();
        assert_eq!(uniforms(&tester)[4..6], [x as f32, y as f32]);
    }

    let id = tester
        .semantics()
        .node_by_role(plico_renderer::SemanticRole::TreeItem, "Workspace", None)
        .unwrap()
        .id;
    assert!(plico_renderer::FrameSource::handle_semantic_action(
        &mut tester.source,
        plico_renderer::SemanticAction::Click { target: id },
    ));
    tester.frame();
    assert_eq!(tester.view().shell.navigation.page(), Page::Workspace);
    assert_eq!(uniforms(&tester)[4..6], [520., 300.]);
}
