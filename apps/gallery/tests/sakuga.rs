use gallery::{
    Gallery,
    component_preview::{ComponentPreview, PreviewView},
};
use plico_desktop::testing::Tester;
use plico_renderer::{
    KeyEvent, KeyPhase, Modifiers, PaintCommand, SemanticRole, SemanticToggleState, UiEvent,
};
use plico_tree::{Size, Theme, TreeTester};
use std::time::Duration;

fn preview(slug: &str) -> TreeTester<PreviewView> {
    let view = ComponentPreview::from_slug(slug)
        .unwrap()
        .tree_view(Theme::light())
        .unwrap();
    TreeTester::with_viewport(view, Size::new(350., 278.))
}

fn key(ui: &mut TreeTester<PreviewView>, key: &str) {
    for phase in [KeyPhase::Down, KeyPhase::Up] {
        ui.source.dispatch(
            &mut ui.text,
            UiEvent::Key(KeyEvent::logical(phase, key, Modifiers::empty())),
        );
    }
    ui.frame();
}

#[test]
fn storm_progress_keeps_the_stepped_slider_stable_during_autoplay() {
    let mut ui = preview("progress--sakuga-storm");
    let initial = ui.find("Upload completion").unwrap();
    let has_lettering = |ui: &TreeTester<PreviewView>| {
        ui.scene.flattened().commands.iter().any(|command| {
            matches!(
                command,
                PaintCommand::Fill {
                    brush: peniko::Brush::Image(_),
                    ..
                }
            )
        })
    };
    assert!(!has_lettering(&ui));
    ui.click("Play");
    let mut previous = 0.;
    for _ in 0..210 {
        ui.advance(Duration::from_millis(17));
        let slider = ui.find("Upload completion").unwrap();
        assert_eq!(slider.id, initial.id);
        assert_eq!(slider.bounds, initial.bounds);
        let value = slider.numeric_value.unwrap();
        assert!(value >= previous && value <= 1.);
        assert!((value * 100. - (value * 100.).round()).abs() < 1e-6);
        previous = value;
    }
    assert_eq!(previous, 1.);
    assert!(ui.has_text("Complete ✓"));
    assert!(
        ui.frame_pending(),
        "completion artwork must play after the bar fills"
    );
    assert!(has_lettering(&ui));
    assert!(ui.settle_for(120, Duration::from_millis(16)));
    assert!(!has_lettering(&ui));
}

#[test]
fn slash_checkbox_keeps_its_keyboard_focus_with_a_custom_ring() {
    let mut ui = preview("checkbox--sakuga-slash");
    let focus_ring = |ui: &TreeTester<PreviewView>| {
        ui.scene.flattened().commands.iter().any(|command| matches!(command,
            PaintCommand::Stroke { brush: peniko::Brush::Solid(color), style, .. }
                if *color == peniko::Color::from_rgb8(0xff, 0x5f, 0xa8) && (style.width - 2.5).abs() < 1e-6))
    };
    assert!(!focus_ring(&ui));
    key(&mut ui, "Tab");
    let checkbox = ui.find("Remember me").unwrap();
    assert_eq!(ui.semantics().focus, Some(checkbox.id));
    assert_eq!(checkbox.states.checked, Some(SemanticToggleState::Off));
    assert!(focus_ring(&ui));

    key(&mut ui, " ");
    let checkbox = ui.find("Remember me").unwrap();
    assert_eq!(ui.semantics().focus, Some(checkbox.id));
    assert_eq!(checkbox.states.checked, Some(SemanticToggleState::On));
}

#[test]
fn slash_checkbox_keeps_the_first_impact_during_a_quick_uncheck() {
    let mut ui = preview("checkbox--sakuga-slash");
    let has_lettering = |ui: &TreeTester<PreviewView>| {
        ui.scene.flattened().commands.iter().any(|command| {
            matches!(
                command,
                PaintCommand::Svg { .. }
                    | PaintCommand::FilteredPicture {
                        source: plico_renderer::PictureSource::RotatedSvg(..),
                        ..
                    }
            )
        })
    };
    assert!(!has_lettering(&ui));
    ui.click("Remember me");
    ui.advance(Duration::from_millis(160));
    assert!(has_lettering(&ui));
    ui.click("Remember me");
    ui.advance(Duration::from_millis(120));
    assert!(has_lettering(&ui));
    assert_eq!(
        ui.find("Remember me").unwrap().states.checked,
        Some(SemanticToggleState::Off)
    );
    ui.advance(Duration::from_secs(1));
    assert!(!has_lettering(&ui));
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
