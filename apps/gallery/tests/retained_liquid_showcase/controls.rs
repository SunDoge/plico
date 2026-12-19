use super::*;

#[test]
fn exhibition_tab_drag_previews_then_commits_or_cancels() {
    use plico_renderer::PointerPhase::*;
    let mut ui = exhibition();
    let week = bounds(&ui, SemanticRole::Tab, "Week");
    let year = bounds(&ui, SemanticRole::Tab, "Year");
    let center = |r: [f32; 4]| {
        (
            f64::from((r[0] + r[2]) * 0.5),
            f64::from((r[1] + r[3]) * 0.5),
        )
    };
    let (x, y) = center(week);
    let (end, _) = center(year);
    let selected = |ui: &TreeTester<RetainedGallery>, label| {
        ui.semantics()
            .node_by_role(SemanticRole::Tab, label, None)
            .unwrap()
            .states
            .selected
    };
    for finish in [Cancel, Up] {
        dispatch_pointer(&mut ui, Down, x, y);
        dispatch_pointer(&mut ui, Move, end, y);
        ui.advance(Duration::from_millis(80));
        assert_eq!(selected(&ui, "Week"), Some(true));
        assert_eq!(selected(&ui, "Year"), Some(false));
        assert_eq!(bounds(&ui, SemanticRole::Tab, "Year"), year);
        dispatch_pointer(&mut ui, finish, end, y);
        assert_eq!(selected(&ui, "Week"), Some(finish == Cancel));
        assert_eq!(selected(&ui, "Year"), Some(finish == Up));
    }
    ui.press_key("ArrowLeft");
    assert_eq!(selected(&ui, "Month"), Some(true));
}

pub(super) fn dispatch_pointer(
    ui: &mut TreeTester<RetainedGallery>,
    phase: plico_renderer::PointerPhase,
    x: f64,
    y: f64,
) {
    use plico_renderer::{Modifiers, Point, PointerButton, PointerPhase};
    ui.source.dispatch(
        &mut ui.text,
        plico_renderer::UiEvent::mouse(
            phase,
            Point { x, y },
            Some(PointerButton::Primary),
            u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
            Modifiers::empty(),
        ),
    );
    ui.frame();
}

#[test]
fn exhibition_alarm_confirms_on_release_and_resets_on_the_clock() {
    use plico_renderer::PointerPhase::*;
    let mut ui = exhibition();
    let alarm = |ui: &TreeTester<RetainedGallery>| {
        ui.semantics()
            .node_by_role(SemanticRole::Button, "Slide to stop", None)
            .unwrap()
            .clone()
    };
    let initial = alarm(&ui);
    let [left, top, right, bottom] = initial.bounds;
    let (x, y) = (f64::from(left + 42.), f64::from((top + bottom) * 0.5));
    for (end, confirmed) in [(x + 30., false), (f64::from(right - 7.), true)] {
        dispatch_pointer(&mut ui, Down, x, y);
        dispatch_pointer(&mut ui, Move, end, y);
        assert!(!alarm(&ui).disabled);
        dispatch_pointer(&mut ui, Up, end, y);
        assert_eq!(alarm(&ui).disabled, confirmed);
        assert_eq!(alarm(&ui).id, initial.id);
    }
    ui.advance(Duration::from_millis(2600));
    assert!(!alarm(&ui).disabled);
}

#[test]
fn exhibition_brightness_preserves_thumb_grab_offset_and_maps_the_track() {
    use plico_renderer::PointerPhase::*;
    let mut ui = exhibition();
    ui.advance(Duration::from_millis(500));
    let brightness = |ui: &TreeTester<RetainedGallery>| {
        ui.semantics()
            .node_by_role(SemanticRole::Slider, "Brightness", None)
            .unwrap()
            .clone()
    };
    let [left, top, right, bottom] = brightness(&ui).bounds;
    let width = f64::from(right - left);
    let y = f64::from((top + bottom) * 0.5);
    let grab = f64::from(left) + width * 0.4 + 14.;
    dispatch_pointer(&mut ui, Down, grab, y);
    assert_eq!(brightness(&ui).numeric_value, Some(40.));
    dispatch_pointer(&mut ui, Move, grab + width * 0.25, y);
    assert_eq!(brightness(&ui).numeric_value, Some(65.));
    dispatch_pointer(&mut ui, Up, grab + width * 0.25, y);
    let x = f64::from(left) + width * 0.05;
    dispatch_pointer(&mut ui, Down, x, y);
    dispatch_pointer(&mut ui, Up, x, y);
    assert_eq!(brightness(&ui).numeric_value, Some(5.));
    ui.press_key("ArrowRight");
    assert_eq!(brightness(&ui).numeric_value, Some(6.));
}

#[test]
fn exhibition_deploy_restarts_its_deadline_after_reset() {
    use plico_renderer::SemanticRole::Button;
    let mut ui = exhibition();
    activate(&mut ui, Button, "Deploy to production");
    ui.advance(Duration::from_millis(700));
    let pending = ui
        .semantics()
        .node_by_role(Button, "Deploying", None)
        .unwrap()
        .clone();
    assert!(pending.disabled);
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target: pending.id })
    );
    activate(&mut ui, Button, "Start over");
    activate(&mut ui, Button, "Deploy to production");
    ui.advance(Duration::from_millis(1399));
    assert!(
        ui.semantics()
            .node_by_role(Button, "Deploying", None)
            .is_some()
    );
    ui.advance(Duration::from_millis(1));
    assert!(
        ui.semantics()
            .node_by_role(Button, "Deployed", None)
            .is_some()
    );
    activate(&mut ui, Button, "Start over");
    assert!(
        ui.semantics()
            .node_by_role(Button, "Deploy to production", None)
            .is_some()
    );
}

#[test]
fn exhibition_toggles_accept_indicator_label_and_keyboard_input() {
    use plico_renderer::{PointerPhase::*, SemanticToggleState::*};
    let mut ui = exhibition();
    for (label, role) in [
        ("Notifications", SemanticRole::Switch),
        ("Remember this device", SemanticRole::CheckBox),
        ("Circle", SemanticRole::CheckBox),
    ] {
        let control = |ui: &TreeTester<RetainedGallery>| {
            ui.semantics()
                .node_by_role(role, label, None)
                .unwrap()
                .clone()
        };
        let node = control(&ui);
        let [left, top, right, bottom] = node.bounds;
        let initial = node.states.checked.unwrap();
        let y = f64::from((top + bottom) * 0.5);
        let toggle = if initial == On { Off } else { On };
        for (x, expected) in [(left + 8., toggle), (right - 8., initial)] {
            dispatch_pointer(&mut ui, Down, f64::from(x), y);
            dispatch_pointer(&mut ui, Up, f64::from(x), y);
            assert_eq!(control(&ui).states.checked, Some(expected), "{label}");
        }
        assert!(
            ui.source
                .handle_semantic_action(SemanticAction::Focus { target: node.id })
        );
        ui.press_key(" ");
        assert_eq!(control(&ui).states.checked, Some(toggle));
        if role == SemanticRole::Switch {
            assert_eq!(toggle, Off);
            let x = f64::from(left + 16.);
            dispatch_pointer(&mut ui, Down, x, y);
            dispatch_pointer(&mut ui, Move, x + 24., y);
            dispatch_pointer(&mut ui, Leave, x + 24., y);
            assert_eq!(control(&ui).states.checked, Some(Off));
            for (delta, expected) in [(5., Off), (24., On)] {
                dispatch_pointer(&mut ui, Down, x, y);
                dispatch_pointer(&mut ui, Move, x + delta, y);
                dispatch_pointer(&mut ui, Up, x + delta, y);
                assert_eq!(control(&ui).states.checked, Some(expected));
            }
        }
    }
}

#[test]
fn tabs_distance_rolls_into_the_final_digit_without_a_last_frame_jump() {
    use plico_tree::widgets::TextWidget;

    let mut ui = exhibition();
    let year = bounds(&ui, SemanticRole::Tab, "Year");
    tap(&mut ui, year);
    let eight_y = |ui: &TreeTester<RetainedGallery>| {
        let tree = &ui.source.tree;
        let id = tree
            .find_widget::<TextWidget>(|w| w.font_size == 60. && w.content == "8")
            .expect("week to year rolls the units digit from 2 to 8");
        tree.rect_of(id).unwrap().y0
    };
    ui.advance(Duration::from_millis(884));
    let before = eight_y(&ui);
    ui.advance(Duration::from_millis(8));
    let middle = eight_y(&ui);
    ui.advance(Duration::from_millis(8));
    let end = eight_y(&ui);
    assert!(before > middle && middle > end);
    assert!(
        middle - end < 0.15,
        "tail positions: {before}, {middle}, {end}"
    );
}

#[test]
fn year_distance_moves_continuously_without_resizing_glyphs_or_tabs() {
    use plico_tree::widgets::TextWidget;

    let mut ui = exhibition();
    let year = bounds(&ui, SemanticRole::Tab, "Year");
    let glyph = |ui: &TreeTester<RetainedGallery>, label: &str| {
        let tree = &ui.source.tree;
        let id = tree
            .find_widget::<TextWidget>(|w| w.content == label && w.font_size >= 24.)
            .unwrap();
        tree.rect_of(id).unwrap()
    };
    let initial = glyph(&ui, "km");
    tap(&mut ui, year);
    let mut previous = initial.x0;
    for step in 1..=57 {
        ui.advance(Duration::from_millis(16));
        let unit = glyph(&ui, "km");
        assert_eq!(unit.y0, initial.y0);
        assert_eq!(bounds(&ui, SemanticRole::Tab, "Year"), year);
        assert_eq!(glyph(&ui, ",").width(), 15.);
        assert!(unit.x0 > previous, "horizontal stall at step {step}");
        if step == 6 {
            assert!((5.0..6.0).contains(&(unit.x0 - initial.x0)));
        }
        if step == 57 {
            assert!(unit.x0 - previous < 0.01);
        }
        previous = unit.x0;
    }
    ui.advance(Duration::from_millis(100));
    assert_eq!(glyph(&ui, "km").x0, previous);
    let week = bounds(&ui, SemanticRole::Tab, "Week");
    tap(&mut ui, week);
    ui.advance(Duration::from_millis(920));
    assert_eq!(glyph(&ui, "km"), initial);
}
