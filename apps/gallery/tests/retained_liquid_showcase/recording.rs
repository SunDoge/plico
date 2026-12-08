use super::*;

#[test]
fn recorded_overview_scenario_runs_through_tree_input_at_1080p() {
    use gallery::retained_gallery::ScenarioState;
    use plico_desktop::{PreviewScenario, PreviewSource};

    let scenario: PreviewScenario<ScenarioState> = serde_json::from_str(include_str!(
        "../../scenarios/liquid-showcase-recording.json"
    ))
    .unwrap();
    let mut ui = TreeTester::with_viewport(
        scenario.state.gallery(),
        Size::new(
            scenario.viewport.width as f32,
            scenario.viewport.height as f32,
        ),
    );
    let play = ui
        .semantics()
        .node_by_role(SemanticRole::Button, "Play", None)
        .unwrap()
        .id;
    let labels = |ui: &TreeTester<RetainedGallery>| {
        [
            bounds(ui, SemanticRole::Label, "Button"),
            bounds(ui, SemanticRole::Label, "Action Button"),
        ]
    };
    let [first, second] = labels(&ui);
    assert_eq!(first[1], second[1]);
    assert!(second[0] > first[2]);
    assert!(bounds(&ui, SemanticRole::Label, "Popover")[3] < 1080.);
    ui.resize(640, 740);
    let [first, second] = labels(&ui);
    assert_eq!(first[0], second[0]);
    assert!(second[1] > first[3]);
    assert_eq!(
        ui.semantics()
            .node_by_role(SemanticRole::Button, "Play", None)
            .unwrap()
            .id,
        play
    );

    ui.resize(scenario.viewport.width, scenario.viewport.height);
    for step in scenario.steps {
        let mut remaining = Duration::from_millis(step.after_ms);
        while !remaining.is_zero() {
            let tick = remaining.min(Duration::from_millis(16));
            ui.advance(tick);
            remaining -= tick;
        }
        ui.source
            .dispatch_preview(&mut ui.text, &step.command)
            .unwrap();
        ui.frame();
    }
    ui.advance(Duration::from_millis(scenario.time_ms));
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Button, "Pause", None)
            .is_some()
    );
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Button, "Tonight at 8", None)
            .is_some()
    );
}
