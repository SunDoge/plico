use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, Modifiers, PaintCommand, Point, PointerButton, PointerEvent, PointerPhase,
    SemanticAction, SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester};

fn viewer() -> TreeTester<RetainedGallery> {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Effects);
    gallery.effects.paused = true;
    TreeTester::with_viewport(gallery, Size::new(1440., 1500.))
}

fn activate(tester: &mut TreeTester<RetainedGallery>, role: SemanticRole, label: &str) {
    let id = tester
        .semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .id;
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::Click { target: id })
    );
    tester.frame();
}

fn set_value(tester: &mut TreeTester<RetainedGallery>, label: &str, value: f64) {
    let id = tester
        .semantics()
        .node_by_role(SemanticRole::Slider, label, None)
        .unwrap()
        .id;
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::SetNumericValue { target: id, value })
    );
    tester.frame();
}

fn pointer(
    tester: &mut TreeTester<RetainedGallery>,
    phase: PointerPhase,
    x: f32,
    y: f32,
    pressed: bool,
) {
    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Pointer(PointerEvent {
            phase,
            position: Point {
                x: f64::from(x),
                y: f64::from(y),
            },
            button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            buttons: u32::from(pressed),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }),
    );
    tester.frame();
}

#[test]
fn material_effects_keep_profiles_prefilter_comparison_and_inset_shadows() {
    let mut tester = viewer();
    for (label, kind) in [("Regular", 1.), ("Clear", 2.), ("Lens", 3.), ("Custom", 0.)] {
        activate(&mut tester, SemanticRole::Button, label);
        let scene = tester.scene.flattened();
        assert!(
            scene
                .commands
                .iter()
                .any(|c| matches!(c, PaintCommand::Shader { effect, .. }
            if effect.values().first() == Some(&24.) && effect.values().get(13) == Some(&kind)))
        );
        assert_eq!(tester.view().effects.glass_style, label.to_lowercase());
        assert!(tester.view().effects.paused);
    }
    set_value(&mut tester, "Pane clarity", 0.8);
    assert!((tester.view().effects.clarity - 0.8).abs() < 0.001);

    let scene = tester.scene.flattened();
    assert_eq!(
        scene
            .commands
            .iter()
            .filter(|c| matches!(c, PaintCommand::InsetBoxShadow { .. }))
            .count(),
        2
    );
    for sigma in [0., 8.] {
        assert!(
            scene
                .commands
                .iter()
                .any(|c| matches!(c, PaintCommand::Shader { effect, .. }
            if effect.prefilter_backdrop() == Some(sigma)))
        );
    }
    let button = tester
        .semantics()
        .node_by_role(SemanticRole::Button, "Unavailable", None)
        .unwrap()
        .clone();
    assert!(button.disabled);
}

#[test]
fn pointer_press_changes_glass_optics_without_moving_the_hit_target() {
    let mut tester = viewer();
    activate(&mut tester, SemanticRole::Button, "Regular");
    let bounds = |tester: &TreeTester<RetainedGallery>| {
        tester
            .semantics()
            .node_by_role(SemanticRole::Button, "Continue", None)
            .unwrap()
            .bounds
    };
    let resting = bounds(&tester);
    let [left, top, right, bottom] = resting;
    let (x, y) = ((left + right) / 2., (top + bottom) / 2.);
    pointer(&mut tester, PointerPhase::Move, x, y, false);
    pointer(&mut tester, PointerPhase::Down, x, y, true);
    tester.advance(Duration::from_millis(150));
    assert_eq!(resting, bounds(&tester));
    let pressed = |tester: &TreeTester<RetainedGallery>| {
        tester.scene.flattened().commands.iter()
        .any(|c| matches!(c, PaintCommand::Shader { effect, .. } if effect.values().get(17) == Some(&1.)))
    };
    assert!(pressed(&tester));
    pointer(&mut tester, PointerPhase::Up, x, y, false);
    tester.advance(Duration::from_millis(200));
    assert!(!pressed(&tester));
}

#[test]
fn glass_controls_keep_guarded_slide_confirmation_and_anchored_choices() {
    let mut tester = viewer();
    activate(&mut tester, SemanticRole::Tab, "Details");
    assert_eq!(tester.view().effects.controls.tab, 1);
    activate(&mut tester, SemanticRole::CheckBox, "Show labels");
    activate(&mut tester, SemanticRole::Switch, "Highlight");
    assert!(tester.view().effects.controls.checked && tester.view().effects.controls.enabled);
    set_value(&mut tester, "Intensity", 65.);
    activate(&mut tester, SemanticRole::Button, "Apply");
    assert!(tester.view().effects.controls.applied);
    activate(&mut tester, SemanticRole::Button, "Reset action");
    assert!(!tester.view().effects.controls.applied);

    let [left, top, right, bottom] = tester.find("Slide to confirm").unwrap().bounds;
    let y = (top + bottom) / 2.;
    let start = left + 12.;
    let end = right - 10.;
    for (from, to, release, confirmed) in [
        (end, end + 180., PointerPhase::Up, false),
        (start, start + 50., PointerPhase::Up, false),
        (start, end, PointerPhase::Cancel, false),
        (start, end, PointerPhase::Up, true),
    ] {
        pointer(&mut tester, PointerPhase::Down, from, y, true);
        pointer(&mut tester, PointerPhase::Move, to, y, true);
        pointer(&mut tester, release, to, y, false);
        assert_eq!(tester.view().effects.controls.confirmed, confirmed);
    }
    activate(&mut tester, SemanticRole::Button, "Actions");
    tester.advance(Duration::from_millis(45));
    let mut halves = Vec::new();
    for command in &tester.scene.flattened().commands {
        if let PaintCommand::Shader { effect, .. } = command
            && let Some(&side) = effect.values().get(39)
            && side != 0.
        {
            assert!(effect.values()[38] > 0.);
            halves.push(side);
        }
    }
    halves.sort_by(f32::total_cmp);
    assert_eq!(halves, [-1., 1.]);
    tester.advance(Duration::from_millis(800));
    activate(&mut tester, SemanticRole::MenuItem, "Reset intensity");
    assert_eq!(tester.view().effects.controls.level, 0.);
    tester.advance(Duration::from_millis(350));
    activate(&mut tester, SemanticRole::ComboBox, "Mode");
    tester.advance(Duration::from_millis(45));
    assert_eq!(
        tester
            .scene
            .flattened()
            .commands
            .iter()
            .filter(|command| {
                matches!(command, PaintCommand::Shader { effect, .. }
                if effect.values().get(39).is_some_and(|side| *side != 0.))
            })
            .count(),
        2,
    );
    activate(&mut tester, SemanticRole::Option, "Clear glass");
    assert_eq!(tester.view().effects.controls.mode, 1);
}

#[cfg(all(feature = "wgpu", target_os = "linux"))]
#[test]
#[ignore = "requires a working wgpu adapter"]
fn full_effects_page_renders_through_wgpu() {
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut tester = viewer();
    let mut render = |tester: &TreeTester<RetainedGallery>| {
        renderer
            .render_scene(&tester.scene, [1440, 1500], [1.; 4], false)
            .unwrap()
    };
    let pixels = render(&tester);
    let pixel_at = |x: usize, y: usize| (y * 1440 + x) * 4;
    let contents = pixel_at(360, 370);
    let outside = pixel_at(5, 370);
    assert_ne!(pixels[contents..contents + 4], pixels[outside..outside + 4]);
    activate(&mut tester, SemanticRole::Button, "Actions");
    tester.advance(Duration::from_millis(45));
    assert_ne!(render(&tester), pixels);
}

#[test]
fn material_buttons_keep_their_intrinsic_size_at_the_capture_viewport() {
    use gallery::retained_gallery::ScenarioState;

    let state = serde_json::from_value::<ScenarioState>(serde_json::json!({
        "router": { "current": "Effects" }, "effects": { "paused": true, "glass_style": "regular" }
    }))
    .unwrap();
    let tester = TreeTester::with_viewport(state.gallery(), Size::new(1120., 900.));
    let snapshot = tester.semantics();
    let buttons = |labels: &[&str]| {
        labels
            .iter()
            .map(|label| {
                let bounds = snapshot
                    .node_by_role(SemanticRole::Button, label, None)
                    .unwrap()
                    .bounds;
                assert!(
                    (40. ..=132.).contains(&(bounds[2] - bounds[0])),
                    "{label}: {bounds:?}"
                );
                assert_eq!(bounds[3] - bounds[1], 40., "{label}: {bounds:?}");
                bounds
            })
            .collect::<Vec<_>>()
    };
    let profiles = buttons(&["Custom", "Regular", "Clear", "Lens"]);
    let actions = buttons(&["Continue", "Secondary", "Unavailable"]);
    for row in [&profiles, &actions] {
        for pair in row.windows(2) {
            assert_eq!(pair[0][1], pair[1][1]);
            assert!(pair[0][2] < pair[1][0]);
        }
    }
}

#[test]
fn glass_switch_commits_indicator_drag_on_release_and_cancels_without_changing_value() {
    let mut tester = viewer();
    let bounds = tester
        .semantics()
        .node_by_role(SemanticRole::Switch, "Highlight", None)
        .unwrap()
        .bounds;
    let start = bounds[0] + 9.;
    let y = (bounds[1] + bounds[3]) * 0.5;
    for (phase, checked) in [(PointerPhase::Cancel, false), (PointerPhase::Up, true)] {
        pointer(&mut tester, PointerPhase::Down, start, y, true);
        pointer(&mut tester, PointerPhase::Move, start + 24., y, true);
        tester.advance(Duration::from_millis(100));
        assert!(!tester.view().effects.controls.enabled);
        pointer(&mut tester, phase, start + 24., y, false);
        assert_eq!(tester.view().effects.controls.enabled, checked);
    }
}
