//! Presentation values survive route unmounts and serialized Gallery scenarios.

use gallery::{
    Page,
    retained_gallery::{RetainedGallery, ScenarioState},
};
use plico::{KeyEvent, KeyPhase, Modifiers};
use plico_dev::StateSnapshot;
use plico_renderer::{FrameSource, SemanticAction, SemanticRole, UiEvent};
use plico_tree::{Size, TreeTester};

type Driver = TreeTester<RetainedGallery>;
const VIEWPORT: Size = Size::new(1120., 820.);

fn go_back(ui: &mut Driver) {
    let back = UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "BrowserBack",
        Modifiers::empty(),
    ));
    assert!(ui.source.dispatch(&mut ui.text, back).handled);
    ui.frame();
}

fn reload(ui: Driver) -> Driver {
    let stored = StateSnapshot::encode(&ui.view().scenario_state()).unwrap();
    drop(ui);
    let restored = stored.decode::<ScenarioState>().unwrap().gallery();
    TreeTester::with_viewport(restored, VIEWPORT)
}

#[test]
fn channel_and_shader_controls_survive_navigation_and_reload() {
    let mut app = RetainedGallery::default();
    app.shell.navigation.go(Page::Controls);
    let mut ui = TreeTester::with_viewport(app, VIEWPORT);

    assert!(ui.has_text("Recommended"));
    ui.click("Beta");
    assert!(ui.has_text("Preview"));
    ui.click("Layout");
    assert_eq!(ui.view().shell.navigation.page(), Page::Layout);
    go_back(&mut ui);
    assert!(ui.has_text("Preview"));

    let mut ui = reload(ui);
    assert!(ui.has_text("Preview"));
    ui.click("Motion");
    let target = ui
        .semantics()
        .node_by_role(SemanticRole::Slider, "Exposure", None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::SetNumericValue { target, value: 0.5 })
    );
    ui.frame();
    ui.click("Pause shader");
    assert!(ui.has_text("Resume shader"));
    ui.click("Layout");
    go_back(&mut ui);
    assert!(ui.has_text("Resume shader"));

    let mut ui = reload(ui);
    assert!(ui.has_text("Resume shader"));
    assert_eq!(
        ui.semantics()
            .node_by_role(SemanticRole::Slider, "Exposure", None)
            .unwrap()
            .numeric_value,
        Some(0.5)
    );
    ui.click("Controls");
    assert!(ui.has_text("Preview"));
}
