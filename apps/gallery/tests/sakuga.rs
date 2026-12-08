use gallery::component_preview::{ComponentPreview, PreviewView};
use plico_renderer::{
    KeyEvent, KeyPhase, Modifiers, PaintCommand, Point, PointerEvent, PointerPhase, SemanticRole,
    SemanticToggleState, UiEvent,
};
use plico_tree::{Size, Theme, TreeTester};
use std::time::Duration;

fn preview(slug: &str) -> TreeTester<PreviewView> {
    let view = ComponentPreview::from_slug(slug)
        .unwrap()
        .tree_view(Theme::light());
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
    let mut ui = preview("tooltip--sakuga-speech");
    let visible_bounds = |ui: &TreeTester<PreviewView>| {
        ui.semantics()
            .nodes
            .iter()
            .find(|node| {
                node.role == SemanticRole::Tooltip && node.label.as_deref() == Some("Helpful hint!")
            })
            .unwrap()
            .bounds
    };
    let move_to = |ui: &mut TreeTester<PreviewView>, x, y| {
        ui.source.dispatch(
            &mut ui.text,
            UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Move,
                position: Point { x, y },
                button: None,
                buttons: 0,
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }),
        );
        ui.frame();
    };
    let painted = |ui: &TreeTester<PreviewView>| {
        ui.scene.flattened().commands.iter().any(
            |command| matches!(command, PaintCommand::GlyphRun { glyphs, .. } if glyphs.len() > 3),
        )
    };
    let help = ui.find("Help").unwrap();
    let [left, top, right, bottom] = help.bounds;
    let (x, y) = (f64::from(left + right) / 2., f64::from(top + bottom) / 2.);
    assert_eq!(visible_bounds(&ui), [0.; 4]);
    move_to(&mut ui, x, y);
    let [tip_left, tip_top, tip_right, tip_bottom] = visible_bounds(&ui);
    assert_eq!(tip_right - tip_left, 135.);
    assert_eq!(tip_bottom - tip_top, 50.);
    assert_eq!(tip_bottom, top - 16.);
    ui.advance(Duration::from_millis(175));
    assert!(painted(&ui));
    assert!(ui.scene.flattened().commands.iter().any(|command| matches!(
        command,
        PaintCommand::Svg { .. }
            | PaintCommand::FilteredPicture {
                source: plico_renderer::PictureSource::RotatedSvg(..),
                ..
            }
    )));
    move_to(&mut ui, 10., 10.);
    assert_eq!(visible_bounds(&ui), [0.; 4]);
    assert!(painted(&ui));
    ui.advance(Duration::from_millis(400));
    assert!(!painted(&ui));

    key(&mut ui, "Tab");
    assert_eq!(ui.semantics().focus, Some(help.id));
    assert_eq!(visible_bounds(&ui)[3], tip_bottom);
    key(&mut ui, "Escape");
    assert_eq!(visible_bounds(&ui), [0.; 4]);
    assert_eq!(ui.semantics().focus, Some(help.id));
    assert!(ui.settle_for(70, Duration::from_millis(16)));
}

fn sprite_poses(ui: &TreeTester<PreviewView>) -> Vec<[f64; 6]> {
    ui.scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Fill {
                brush: peniko::Brush::Image(_),
                transform,
                ..
            } => Some(transform.as_coeffs()),
            _ => None,
        })
        .collect()
}

#[test]
fn splash_switch_samples_the_sprite_sheet_without_replacing_the_hit_box() {
    let mut ui = preview("switch--sakuga-splash");
    let original = ui.find("Notifications").unwrap();
    let rest = sprite_poses(&ui);
    assert_eq!(rest.len(), 1);
    ui.click_button("Notifications");
    ui.advance(Duration::from_millis(100));
    let early = sprite_poses(&ui);
    ui.advance(Duration::from_millis(200));
    let later = sprite_poses(&ui);
    assert_ne!(early, rest);
    assert_ne!(later, early);
    let node = ui.find("Notifications").unwrap();
    assert_eq!((node.id, node.bounds), (original.id, original.bounds));
    assert_eq!(node.states.checked, Some(SemanticToggleState::On));

    key(&mut ui, " ");
    ui.advance(Duration::from_millis(450));
    assert_eq!(sprite_poses(&ui), rest);
    assert_eq!(
        ui.find("Notifications").unwrap().states.checked,
        Some(SemanticToggleState::Off)
    );
    assert!(!ui.frame_pending());
}

#[test]
fn impact_button_keeps_its_hit_box_and_retires_the_activation_artwork() {
    let mut ui = preview("button--sakuga-impact");
    let initial = ui.find("Confirm").unwrap();
    assert!(sprite_poses(&ui).is_empty());
    ui.click_button("Confirm");
    ui.advance(Duration::from_millis(420));
    assert_eq!(sprite_poses(&ui).len(), 1);
    assert!(ui.has_text("✓"));
    let active = ui.find("Confirm").unwrap();
    assert_eq!((active.id, active.bounds), (initial.id, initial.bounds));
    ui.advance(Duration::from_millis(1500));
    assert!(sprite_poses(&ui).is_empty());
    assert!(!ui.has_text("✓"));
    assert!(!ui.frame_pending());
}

#[test]
fn streak_toast_announces_once_and_supports_dismiss_and_timeout() {
    let mut ui = preview("toast--sakuga-streak");
    ui.set_accessibility_enabled(true);
    ui.click_button("Notify");
    assert_eq!(
        ui.take_accessibility_announcements(),
        ["Saved successfully!"]
    );
    ui.advance(Duration::from_millis(300));
    assert!(ui.has_text("Saved successfully!"));
    assert_eq!(sprite_poses(&ui).len(), 1);
    ui.click_button("Dismiss toast");
    ui.advance(Duration::from_millis(300));
    assert!(ui.find("Dismiss toast").is_none());

    ui.click_button("Notify");
    assert_eq!(
        ui.take_accessibility_announcements(),
        ["Saved successfully!"]
    );
    ui.advance(Duration::from_secs(3));
    assert!(ui.find("Dismiss toast").is_none());
    assert!(ui.take_accessibility_announcements().is_empty());
}

#[test]
fn speed_slider_shows_the_release_artwork_without_moving_the_hit_box() {
    let mut ui = preview("slider--sakuga-speed");
    let initial = ui.find("Volume").unwrap();
    let [left, top, right, bottom] = initial.bounds;
    let send = |ui: &mut TreeTester<PreviewView>, phase, x| {
        ui.source.dispatch(
            &mut ui.text,
            UiEvent::Pointer(PointerEvent {
                phase,
                position: Point {
                    x,
                    y: f64::from((top + bottom) * 0.5),
                },
                button: Some(plico_renderer::PointerButton::Primary),
                buttons: u32::from(phase != PointerPhase::Up),
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }),
        );
        ui.frame();
    };
    send(&mut ui, PointerPhase::Down, f64::from(left + 45.));
    send(&mut ui, PointerPhase::Move, f64::from(right + 15.));
    ui.advance(Duration::from_millis(40));
    send(&mut ui, PointerPhase::Up, f64::from(right + 15.));
    ui.advance(Duration::from_millis(120));
    assert_eq!(sprite_poses(&ui).len(), 1);
    let slider = ui.find("Volume").unwrap();
    assert_eq!((slider.id, slider.bounds), (initial.id, initial.bounds));
    assert_eq!(slider.numeric_value, Some(100.));
    ui.advance(Duration::from_millis(850));
    assert!(sprite_poses(&ui).is_empty());
}

#[test]
fn pop_radio_keeps_keyboard_selection_and_plays_activation_art() {
    let mut ui = preview("radio--sakuga-pop");
    let medium = ui.find("Medium").unwrap();
    key(&mut ui, "Tab");
    assert_eq!(ui.semantics().focus, Some(ui.find("Small").unwrap().id));
    key(&mut ui, "ArrowDown");
    ui.advance(Duration::from_millis(150));
    assert_eq!(ui.semantics().focus, Some(medium.id));
    assert_eq!(
        ui.find("Medium").unwrap().states.checked,
        Some(SemanticToggleState::On)
    );
    assert_eq!(sprite_poses(&ui).len(), 1);
    assert!(ui.settle_for(90, Duration::from_millis(16)));
    assert!(sprite_poses(&ui).is_empty());
}

#[test]
fn stars_rating_animates_without_replacing_its_slider_and_clears_on_repeat() {
    let mut ui = preview("rating--sakuga-stars");
    let initial = ui.find("Rating").unwrap();
    assert_eq!(initial.numeric_value, Some(0.));
    let [_, top, right, bottom] = initial.bounds;

    ui.click_point(right - 10., (top + bottom) / 2.);
    ui.advance(Duration::from_millis(350));
    let rated = ui.find("Rating").unwrap();
    assert_eq!((rated.id, rated.bounds), (initial.id, initial.bounds));
    assert_eq!(rated.numeric_value, Some(5.));
    assert_eq!(sprite_poses(&ui).len(), 1);

    ui.click_point(right - 10., (top + bottom) / 2.);
    assert_eq!(ui.find("Rating").unwrap().numeric_value, Some(0.));
    key(&mut ui, "ArrowRight");
    assert_eq!(ui.find("Rating").unwrap().numeric_value, Some(1.));
}

#[test]
fn dust_input_animates_focus_and_keeps_text_edits_when_motion_settles() {
    let mut ui = preview("text-input--sakuga-dust");
    let input = ui.find("Message").unwrap();
    key(&mut ui, "Tab");
    assert_eq!(ui.semantics().focus, Some(input.id));
    assert!(ui.frame_pending());
    assert!(ui.settle_for(40, Duration::from_millis(16)));

    ui.type_text("hello");
    assert!(ui.frame_pending());
    ui.advance(Duration::from_millis(60));
    let edited = ui.find("Message").unwrap();
    assert_eq!(edited.id, input.id);
    assert_eq!(edited.value.as_deref(), Some("hello"));
    let dust_strokes = ui.scene.flattened().commands.iter().any(|command| {
        matches!(command,
            PaintCommand::Stroke { brush: peniko::Brush::Solid(color), style, .. }
            if *color == peniko::Color::from_rgb8(0x5a, 0x4f, 0xd8) && (style.width - 1.08).abs() < 0.01)
    });
    assert!(dust_strokes);
    assert!(ui.settle_for(40, Duration::from_millis(16)));
    assert_eq!(ui.find("Message").unwrap().bounds, input.bounds);
}
