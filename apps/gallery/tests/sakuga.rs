use gallery::{Gallery, component_preview::ComponentPreview};
use plico_desktop::testing::Tester;
use plico_renderer::{SemanticRole, SemanticToggleState};
use std::time::Duration;

#[test]
fn storm_progress_keeps_the_stepped_slider_stable_during_autoplay() {
    let app = Gallery {
        component_preview: ComponentPreview::from_slug("progress--sakuga-storm"),
        ..Default::default()
    };
    let mut tester = Tester::new(app, 350, 278).unwrap();
    tester.click("Play").unwrap();
    for _ in 0..210 {
        tester.advance(Duration::from_millis(17)).unwrap();
    }
    assert!(tester.has_text("Complete ✓"));
    let slider = tester
        .get_by_role(SemanticRole::Slider, "Upload completion")
        .unwrap();
    assert_eq!(slider.numeric_value, Some(1.));
}

#[test]
fn slash_checkbox_keeps_its_keyboard_focus_with_a_custom_ring() {
    let app = Gallery {
        component_preview: ComponentPreview::from_slug("checkbox--sakuga-slash"),
        ..Default::default()
    };
    let mut tester = Tester::new(app, 350, 278).unwrap();
    tester.key("Tab").unwrap();
    let checkbox = |tester: &Tester<Gallery>| {
        tester
            .get_by_role(SemanticRole::CheckBox, "Remember me")
            .unwrap()
    };
    assert_eq!(tester.snapshot().focus, Some(checkbox(&tester).id));
    assert_eq!(
        checkbox(&tester).states.checked,
        Some(SemanticToggleState::Off)
    );
    assert!(
        tester
            .placed_nodes()
            .iter()
            .all(|node| node.paint.outline_color.is_none())
    );
    tester.key(" ").unwrap();
    assert_eq!(
        checkbox(&tester).states.checked,
        Some(SemanticToggleState::On)
    );
}

#[test]
fn slash_checkbox_keeps_the_first_impact_during_a_quick_uncheck() {
    let app = Gallery {
        component_preview: ComponentPreview::from_slug("checkbox--sakuga-slash"),
        ..Default::default()
    };
    let mut tester = Tester::new(app, 350, 278).unwrap();
    let has_lettering = |tester: &Tester<Gallery>| {
        tester
            .placed_nodes()
            .iter()
            .any(|node| node.paint.svg.is_some())
    };
    assert!(!has_lettering(&tester));
    tester.click("Remember me").unwrap();
    tester.advance(Duration::from_millis(160)).unwrap();
    assert!(has_lettering(&tester));
    tester.click("Remember me").unwrap();
    tester.advance(Duration::from_millis(120)).unwrap();
    assert!(has_lettering(&tester));
    assert_eq!(
        tester
            .get_by_role(SemanticRole::CheckBox, "Remember me")
            .unwrap()
            .states
            .checked,
        Some(SemanticToggleState::Off)
    );
    tester.advance(Duration::from_secs(1)).unwrap();
    assert!(!has_lettering(&tester));
}

#[test]
fn speech_tooltip_opens_immediately_and_retains_its_exit() {
    let app = Gallery {
        component_preview: ComponentPreview::from_slug("tooltip--sakuga-speech"),
        ..Default::default()
    };
    let mut tester = Tester::new(app, 350, 278).unwrap();
    let visible = |tester: &Tester<Gallery>| {
        let [x, _, right, _] = tester
            .get_by_role(SemanticRole::Tooltip, "Helpful hint!")
            .unwrap()
            .bounds;
        right > x
    };
    let [left, top, right, bottom] = tester
        .get_by_role(SemanticRole::Button, "Help")
        .unwrap()
        .bounds;
    let (x, y) = (f64::from(left + right) / 2., f64::from(top + bottom) / 2.);
    assert!(!visible(&tester));
    tester.move_pointer(x, y).unwrap();
    tester.advance(Duration::ZERO).unwrap();
    assert!(visible(&tester));
    tester.advance(Duration::from_millis(175)).unwrap();
    tester.move_pointer(10., 10.).unwrap();
    tester.advance(Duration::ZERO).unwrap();
    assert!(!visible(&tester));
    let painted = |tester: &Tester<Gallery>| {
        tester
            .placed_nodes()
            .iter()
            .any(|node| node.paint.text.as_deref() == Some("Helpful hint!"))
    };
    assert!(painted(&tester));
    tester.advance(Duration::from_millis(400)).unwrap();
    assert!(!painted(&tester));
    tester.key("Tab").unwrap();
    tester.advance(Duration::ZERO).unwrap();
    assert!(visible(&tester));
    tester.key("Escape").unwrap();
    assert!(!visible(&tester));
}
