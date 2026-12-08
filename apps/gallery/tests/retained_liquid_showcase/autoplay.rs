use super::*;
use plico_renderer::{
    PaintCommand, SemanticRole::*, SemanticToggleState::*, UiEvent, WindowMetrics,
};

const TOGGLE: &str = "Autoplay animations";

fn showcase(width: u32, height: u32) -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::LiquidGlassShowcase);
    TreeTester::with_viewport(view, Size::new(width as f32, height as f32))
}

fn has_select_glass(ui: &TreeTester<RetainedGallery>) -> bool {
    ui.scene.flattened().commands.iter().any(|command| {
        matches!(command, PaintCommand::Shader { effect, .. }
            if effect.values().get(39).is_some_and(|side| *side != 0.))
    })
}

fn start(ui: &mut TreeTester<RetainedGallery>) {
    ui.click_toggle(TOGGLE);
    ui.advance(Duration::from_millis(300));
}

#[test]
fn showcase_replays_visible_popups_without_exposing_them_or_capturing_focus() {
    for (width, height, visible) in [(1920, 1080, true), (1120, 820, false)] {
        let mut ui = showcase(width, height);
        let slider = ui
            .semantics()
            .node_by_role(Slider, "Brightness", None)
            .unwrap()
            .id;
        ui.click_toggle(TOGGLE);
        assert!(
            ui.source
                .handle_semantic_action(SemanticAction::Focus { target: slider })
        );
        ui.frame();
        let focus = ui.source.focused();
        assert!(focus.is_some());
        ui.advance(Duration::from_millis(300));
        ui.advance(Duration::from_millis(65));
        assert_eq!(has_select_glass(&ui), visible);
        assert_eq!(ui.source.focused(), focus);
        let semantics = ui.semantics();
        for (role, label) in [
            (ListBox, "Delivery"),
            (Menu, "Options"),
            (Menu, "More"),
            (Dialog, "Remind me"),
        ] {
            assert!(
                semantics.node_by_role(role, label, None).is_none(),
                "{label}"
            );
        }
        let delivery = semantics.node_by_role(ComboBox, "Delivery", None).unwrap();
        assert_eq!(delivery.states.expanded, Some(false));
        assert!(delivery.active_descendant.is_none());
        assert!(delivery.controls.is_empty());

        if visible {
            tap(&mut ui, delivery.bounds);
            ui.advance(Duration::from_millis(2800));
            let semantics = ui.semantics();
            assert_eq!(
                semantics
                    .node_by_role(ComboBox, "Delivery", None)
                    .unwrap()
                    .states
                    .expanded,
                Some(true)
            );
            assert!(semantics.node_by_role(Option, "Same day", None).is_some());
            assert!(semantics.node_by_role(Menu, "Options", None).is_none());
            ui.press_key("Escape");
        }
        ui.click_toggle(TOGGLE);
        ui.advance(Duration::from_secs(4));
        assert_eq!(
            ui.semantics()
                .node_by_role(ComboBox, "Delivery", None)
                .unwrap()
                .states
                .expanded,
            Some(false)
        );
    }
}

#[test]
fn showcase_autoplay_loops_and_restores_manual_values_and_reduced_motion() {
    let mut ui = showcase(1920, 1080);
    let brightness = |ui: &TreeTester<RetainedGallery>| {
        ui.semantics()
            .node_by_role(Slider, "Brightness", None)
            .unwrap()
            .clone()
    };
    let target = brightness(&ui).id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::SetNumericValue { target, value: 65. })
    );
    ui.frame();
    ui.advance(Duration::from_secs(8));
    assert_eq!(brightness(&ui).numeric_value, Some(65.));
    start(&mut ui);
    ui.advance(Duration::from_millis(200));
    assert!(ui.find("Deploying").is_some());
    assert_eq!(brightness(&ui).numeric_value, Some(82.));
    assert_eq!(
        ui.semantics()
            .node_by_role(Tab, "Year", None)
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    assert_eq!(ui.scene.flattened().commands.iter().filter(|command| {
        matches!(command, PaintCommand::Shader { effect, .. } if effect.values().get(22) == Some(&2.))
    }).count(), 3);
    ui.advance(Duration::from_millis(1200));
    assert!(ui.find("Deployed").is_some());
    ui.advance(Duration::from_millis(1400));
    assert!(ui.find("Play").is_some());
    ui.advance(Duration::from_millis(750));
    assert!(morph_face(&ui).is_none());
    ui.advance(Duration::from_millis(200));
    ui.advance(Duration::from_millis(200));
    assert!(ui.find("Deploying").is_some());
    assert!(morph_face(&ui).is_some());

    ui.click_toggle(TOGGLE);
    ui.advance(Duration::from_secs(4));
    assert_eq!(brightness(&ui).numeric_value, Some(65.));
    assert!(ui.find("Play").is_some());
    start(&mut ui);
    ui.source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics {
            reduced_motion: true,
            ..Default::default()
        }));
    ui.frame();
    ui.advance(Duration::from_secs(4));
    let semantics = ui.semantics();
    let toggle = semantics.node_by_role(CheckBox, TOGGLE, None).unwrap();
    assert!(toggle.disabled);
    assert_eq!(toggle.states.checked, Some(Off));
    assert!(ui.find("Play").is_some());
    assert!(morph_face(&ui).is_none());
}
