use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester};

#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;

#[path = "retained_liquid_showcase/autoplay.rs"]
mod autoplay;
#[path = "retained_liquid_showcase/controls.rs"]
mod controls;
#[path = "retained_liquid_showcase/optics.rs"]
mod optics;
#[path = "retained_liquid_showcase/recording.rs"]
mod recording;

fn gallery(page: Page) -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(page);
    TreeTester::with_viewport(view, Size::new(1920., 1750.))
}

fn activate(ui: &mut TreeTester<RetainedGallery>, role: SemanticRole, label: &str) {
    let node = ui.semantics().node_by_role(role, label, None).unwrap().id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target: node })
    );
    ui.frame();
}

#[test]
fn large_exhibition_mounts_original_specimens() {
    let mut ui = gallery(Page::LiquidGlass);
    assert!(ui.has_text("Glass that bends the page."));
    assert!(ui.has_text("Istanbul"));
    activate(&mut ui, SemanticRole::Button, "Play");
    assert!(ui.find("Pause").is_some());
    activate(&mut ui, SemanticRole::Button, "Deploy to production");
    assert!(ui.find("Deploying").is_some());
    ui.advance(Duration::from_millis(1400));
    assert!(ui.find("Deployed").is_some());
}

#[test]
fn delivery_selection_commits_and_reminder_selection_closes_its_portal() {
    let mut ui = gallery(Page::LiquidGlassShowcase);
    activate(&mut ui, SemanticRole::ComboBox, "Delivery");
    activate(&mut ui, SemanticRole::Option, "Express");
    let semantics = ui.semantics();
    let delivery = semantics
        .node_by_role(SemanticRole::ComboBox, "Delivery", None)
        .unwrap();
    assert_eq!(delivery.value.as_deref(), Some("Express"));
    activate(&mut ui, SemanticRole::Button, "Remind me");
    activate(&mut ui, SemanticRole::Button, "Tonight at 8");
    assert!(ui.find("Tonight at 8").is_some());
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Dialog, "Remind me", None)
            .is_none()
    );
}

#[test]
fn centered_showcase_panels_throw_in_opposite_directions_then_return_to_the_trigger() {
    use plico_renderer::PaintCommand;

    let mut ui = exhibition();
    for (label, direction) in [("Options", 1.), ("Remind me", -1.), ("More", 1.)] {
        let anchor = bounds(&ui, SemanticRole::Button, label);
        tap(&mut ui, anchor);
        ui.advance(Duration::from_millis(64));
        let (initial, expanded) = morph_face(&ui).expect("carried trigger");
        assert!(!expanded);
        assert!((initial[3] - initial[1] - (anchor[3] - anchor[1])).abs() < 1.);
        assert!(
            (initial[1] - anchor[1]) * direction > 2.,
            "{label}: {initial:?} {anchor:?}"
        );

        ui.advance(Duration::from_millis(144));
        let (growing, expanded) = morph_face(&ui).expect("morphing panel");
        assert!(expanded && growing[3] - growing[1] > anchor[3] - anchor[1] + 24.);
        assert!(ui.scene.flattened().commands.iter().any(|command| {
            matches!(
                command,
                PaintCommand::PushLayer {
                    filter: Some(_),
                    ..
                }
            )
        }));

        ui.advance(Duration::from_millis(1150));
        let (settled, _) = morph_face(&ui).unwrap();
        ui.press_key("Escape");
        ui.advance(Duration::from_millis(125));
        let (closing, _) = morph_face(&ui).unwrap();
        assert!(closing[3] - closing[1] < settled[3] - settled[1] - 24.);
        assert!(closing[3] - closing[1] > anchor[3] - anchor[1]);
        ui.advance(Duration::from_millis(600));
        assert!(morph_face(&ui).is_none());
    }
}

fn exhibition() -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::LiquidGlass);
    TreeTester::with_viewport(view, Size::new(1280., 4400.))
}

fn bounds(ui: &TreeTester<RetainedGallery>, role: SemanticRole, label: &str) -> [f32; 4] {
    ui.semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .bounds
}

fn tap(ui: &mut TreeTester<RetainedGallery>, [left, top, right, bottom]: [f32; 4]) {
    use plico_renderer::{Modifiers, Point, PointerButton, PointerPhase};
    let point = Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from((top + bottom) * 0.5),
    };
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        let event = pointer_events::event(
            phase,
            point,
            Some(PointerButton::Primary),
            u32::from(phase == PointerPhase::Down),
            Modifiers::empty(),
        );
        assert!(ui.source.dispatch(&mut ui.text, event).handled);
    }
    ui.frame();
}

fn morph_face(ui: &TreeTester<RetainedGallery>) -> Option<([f32; 4], bool)> {
    use plico_renderer::PaintCommand;
    ui.scene.flattened().commands.iter().find_map(|command| {
        let PaintCommand::Shader { effect, transform } = command else {
            return None;
        };
        if effect.values().get(22) != Some(&2.) {
            return None;
        }
        let [_, _, _, _, x, y] = transform.as_coeffs().map(|value| value as f32);
        let [w, h] = effect.logical_size();
        Some((
            [x + 44., y + 44., x + w - 44., y + h - 44.],
            effect.values()[23] == 1.,
        ))
    })
}

#[test]
fn exhibition_places_glass_choices_and_reuses_four_distinct_menu_commands() {
    let mut ui = exhibition();
    let delivery = bounds(&ui, SemanticRole::ComboBox, "Delivery");
    tap(&mut ui, delivery);
    let list = bounds(&ui, SemanticRole::ListBox, "Delivery");
    assert!((list[1] - delivery[3] - 12.).abs() < 1.);
    ui.advance(Duration::from_millis(96));
    let (y, height) = stretched_face(&ui).expect("stretched select surface");
    assert!(height < 90. && y <= delivery[3] + 12.);
    ui.advance(Duration::from_millis(800));
    let express = bounds(&ui, SemanticRole::Option, "Express");
    assert!((express[3] - express[1] - 40.).abs() < 1.);
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Option, "Pickup (closed today)", None)
            .unwrap()
            .disabled
    );
    tap(&mut ui, express);
    ui.advance(Duration::from_millis(900));
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::ListBox, "Delivery", None)
            .is_none()
    );

    for (trigger, centered) in [("Options", true), ("Actions", false)] {
        let anchor = bounds(&ui, SemanticRole::Button, trigger);
        for command in ["Duplicate", "Share"] {
            tap(&mut ui, anchor);
            let panel = bounds(&ui, SemanticRole::Menu, trigger);
            if centered {
                assert!((panel[1] + panel[3] - anchor[1] - anchor[3]).abs() < 2.);
            } else {
                assert!((panel[1] - anchor[3] - 12.).abs() < 1.);
            }
            assert!((panel[0] + panel[2] - anchor[0] - anchor[2]).abs() < 2.);
            for label in ["Rename", "Duplicate", "Share", "Delete"] {
                let row = bounds(&ui, SemanticRole::MenuItem, label);
                assert!((row[3] - row[1] - 40.).abs() < 1.);
            }
            if !centered {
                ui.advance(Duration::from_millis(110));
                let (_, early) = stretched_face(&ui).unwrap();
                ui.advance(Duration::from_millis(790));
                let (_, settled) = stretched_face(&ui).unwrap();
                assert!(settled > early + 40.);
            } else {
                ui.advance(Duration::from_millis(900));
            }
            let row = bounds(&ui, SemanticRole::MenuItem, command);
            tap(&mut ui, row);
            ui.advance(Duration::from_millis(900));
            assert!(
                ui.semantics()
                    .node_by_role(SemanticRole::Menu, trigger, None)
                    .is_none()
            );
        }
    }
}

fn stretched_face(ui: &TreeTester<RetainedGallery>) -> Option<(f32, f32)> {
    use plico_renderer::PaintCommand;
    ui.scene.flattened().commands.iter().find_map(|command| {
        let PaintCommand::Shader { effect, transform } = command else {
            return None;
        };
        if effect.values().get(13) != Some(&5.) || effect.values().get(22) != Some(&0.) {
            return None;
        }
        Some((
            transform.as_coeffs()[5] as f32 + 28.,
            effect.logical_size()[1] - 56.,
        ))
    })
}

#[cfg(all(feature = "wgpu", target_os = "linux"))]
#[test]
#[ignore = "requires a working wgpu adapter"]
fn showcase_renders_centered_morph_and_staggered_rows_through_wgpu() {
    let mut ui = gallery(Page::LiquidGlassShowcase);
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut render = |ui: &TreeTester<RetainedGallery>| {
        renderer
            .render_scene(&ui.scene, [1920, 1750], [1.; 4], false)
            .unwrap()
    };
    let resting = render(&ui);
    activate(&mut ui, SemanticRole::Button, "Options");
    ui.advance(Duration::from_millis(208));
    assert_ne!(render(&ui), resting);
    ui.press_key("Escape");
    ui.advance(Duration::from_millis(750));

    activate(&mut ui, SemanticRole::Button, "Actions");
    ui.advance(Duration::from_millis(395));
    assert_ne!(render(&ui), resting);
}
