use std::time::Duration;

use kurbo::{Point as KurboPoint, Shape};
use peniko::Brush;
use plico_renderer::{
    FrameSource, PaintCommand, Point, PointerButton, PointerEvent, PointerPhase, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Buttons {
    declarations: usize,
    disabled: bool,
    hidden: bool,
    in_toolbar: bool,
    theme: Theme,
}

impl TreeView for Buttons {
    fn theme(&self) -> Theme {
        self.theme
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        if !self.hidden {
            let body = |ui: &mut Ui<'_>| {
                button("Save")
                    .size(120., 40.)
                    .disabled(self.disabled)
                    .show(ui);
            };
            column().show(ui, |ui| {
                if self.in_toolbar {
                    toolbar().show(ui, body);
                } else {
                    body(ui);
                }
            });
        }
    }
}

fn pointer(phase: PointerPhase) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x: 20., y: 20. },
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        buttons: u32::from(phase == PointerPhase::Down),
        modifiers: Default::default(),
        properties: Default::default(),
    })
}

fn face(ui: &TreeTester<Buttons>) -> Option<peniko::Color> {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Fill {
                brush: Brush::Solid(color),
                shape,
                transform,
                ..
            } if shape.contains(transform.inverse() * KurboPoint::new(20., 20.))
                && transform.transform_rect_bbox(shape.bounding_box()).width() <= 120. =>
            {
                Some(*color)
            }
            _ => None,
        })
}

#[test]
fn hover_and_press_animate_without_declarations_or_layout_and_then_sleep() {
    let mut ui = TreeTester::with_viewport(Buttons::default(), Size::new(300., 200.));
    let declarations = ui.view().declarations;
    let idle = face(&ui);
    let button_id = ui.find("Save").unwrap().id;
    ui.source
        .dispatch(&mut ui.text, pointer(PointerPhase::Move));
    ui.frame();
    assert!(ui.source.has_anim());
    ui.advance(Duration::from_millis(40));
    assert_ne!(face(&ui), idle);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.find("Save").unwrap().id, button_id);
    assert_eq!(ui.view().declarations, declarations);

    let hovered = face(&ui);
    ui.source
        .dispatch(&mut ui.text, pointer(PointerPhase::Down));
    ui.frame();
    let declarations = ui.view().declarations;
    ui.advance(Duration::from_secs(2));
    assert_ne!(face(&ui), hovered);
    assert!(!ui.source.has_anim());
    assert_eq!(ui.view().declarations, declarations);
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 0);
}

#[test]
fn reduced_motion_theme_change_disable_and_unmount_settle_the_button() {
    use plico_tree::style::resolve_color;

    let mut ui = TreeTester::with_viewport(Buttons::default(), Size::new(300., 200.));
    ui.source
        .dispatch(&mut ui.text, pointer(PointerPhase::Move));
    ui.frame();
    assert!(ui.source.has_anim());
    ui.source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    ui.frame();
    assert_eq!(
        face(&ui),
        Some(resolve_color(ui.source.tree.theme(), Color::ControlHover))
    );
    assert!(!ui.source.has_anim());

    ui.source
        .tree
        .set_display_preferences(plico::DisplayPreferences::default());
    ui.source
        .update(|view| view.theme.control_hover ^= 0x111111);
    ui.frame();
    assert_eq!(
        face(&ui),
        Some(resolve_color(ui.source.tree.theme(), Color::ControlHover))
    );
    assert!(!ui.source.has_anim());

    ui.source.update(|view| view.disabled = true);
    ui.frame();
    assert!(ui.scene.flattened().commands.iter().any(|command| {
        matches!(command, PaintCommand::PushLayer { alpha, .. } if (*alpha - 0.45).abs() < f32::EPSILON)
    }));
    assert!(ui.find("Save").unwrap().disabled);
    assert!(!ui.source.has_anim());

    ui.source.update(|view| view.disabled = false);
    ui.frame();
    ui.source
        .dispatch(&mut ui.text, pointer(PointerPhase::Leave));
    ui.frame();
    assert!(ui.source.has_anim());
    ui.source.update(|view| view.hidden = true);
    ui.frame();
    assert!(ui.find("Save").is_none());
    assert!(!ui.source.has_anim());
}

#[test]
fn focus_ring_fades_without_layout_and_cleans_up_on_blur() {
    use plico_renderer::SemanticAction;

    let mut ui = TreeTester::with_viewport(Buttons::default(), Size::new(300., 200.));
    let target = ui.find("Save").unwrap().id;
    let ring = |ui: &TreeTester<Buttons>| {
        ui.scene
            .flattened()
            .commands
            .iter()
            .find_map(|command| match command {
                PaintCommand::Stroke {
                    style,
                    brush: Brush::Solid(color),
                    ..
                } if style.width == 2. => Some(color.to_rgba8().a),
                _ => None,
            })
    };

    assert_eq!(ring(&ui), None);
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target })
    );
    ui.frame();
    let declarations = ui.view().declarations;
    ui.advance(Duration::from_millis(32));
    assert!(matches!(ring(&ui), Some(1..=254)));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.view().declarations, declarations);
    ui.advance(Duration::from_secs(1));
    assert_eq!(ring(&ui), Some(255));

    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Blur { target })
    );
    ui.frame();
    ui.advance(Duration::from_millis(32));
    assert!(matches!(ring(&ui), Some(1..=254)));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.advance(Duration::from_secs(1));
    assert_eq!(ring(&ui), None);
    assert!(!ui.source.has_anim());
}

#[test]
fn composed_toolbar_buttons_are_transparent_at_rest_and_hover_without_rebuilding() {
    let view = Buttons {
        in_toolbar: true,
        ..Default::default()
    };
    let mut ui = TreeTester::with_viewport(view, Size::new(300., 200.));
    assert_eq!(face(&ui), None);

    ui.source
        .dispatch(&mut ui.text, pointer(PointerPhase::Move));
    ui.frame();
    let declarations = ui.view().declarations;
    ui.advance(Duration::from_millis(50));
    assert!(matches!(
        face(&ui).map(|color| color.to_rgba8().a),
        Some(1..=254)
    ));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.view().declarations, declarations);
    ui.advance(Duration::from_secs(1));
    assert_eq!(face(&ui).unwrap().to_rgba8().a, 255);
    assert!(!ui.source.has_anim());
}
