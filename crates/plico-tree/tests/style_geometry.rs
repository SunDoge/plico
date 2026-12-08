#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;

use std::time::Duration;

use kurbo::{Rect, Shape};
use peniko::Brush;
use plico::{Animation, DisplayPreferences, Easing};
use plico_renderer::{
    FrameSource, Modifiers, PaintCommand, Point, PointerButton, PointerPhase, SemanticAction,
};
use plico_tree::{Size, TreeTester, prelude::*, style::resolve_color};

#[derive(Default)]
struct Demo {
    roomy: bool,
    locked: bool,
    calls: usize,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        column().align(Align::Start).show(ui, |ui| {
            column()
                .width(200.)
                .padding_x(if self.roomy { 30. } else { 10. })
                .padding_y(6.)
                .border(2., Color::Border)
                .animate_style(Animation::tween(Duration::from_millis(240), Easing::Linear))
                .show(ui, |ui| {
                    button("Action").height(32.).disabled(self.locked).show(ui);
                });
            column()
                .width(80.)
                .height(24.)
                .clip(true)
                .radius(6.)
                .group("Clip")
                .show(ui, |ui| {
                    column().height(100.).shrink(0.).show(ui, |ui| {
                        text("Clipped content").wrap(true).show(ui);
                    });
                });
        });
    }
}

fn bounds(ui: &TreeTester<Demo>, label: &str) -> Rect {
    let [left, top, right, bottom] = ui.find(label).unwrap().bounds.map(f64::from);
    Rect::new(left, top, right, bottom)
}

#[test]
fn borders_padding_clips_and_keyboard_only_focus_are_real_backend_properties() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(400., 300.));
    ui.source.tree.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    ui.frame();
    let action = bounds(&ui, "Action");
    assert_eq!(action.origin(), kurbo::Point::new(12., 8.));
    let border = resolve_color(ui.source.tree.theme(), Color::Border);
    let scene = ui.scene.flattened();
    assert!(scene.commands.iter().any(|command| {
        if let PaintCommand::Fill {
            brush: Brush::Solid(color),
            shape,
            transform,
            ..
        } = command
        {
            let bounds = transform.transform_rect_bbox(shape.bounding_box());
            *color == border
                && (bounds.width() - action.width()).abs() < 0.01
                && bounds.contains(action.center())
        } else {
            false
        }
    }));
    let clip = bounds(&ui, "Clip");
    assert!(scene.commands.iter().any(|command| {
        matches!(command, PaintCommand::PushClip { clip: shape, transform }
            if (transform.transform_rect_bbox(shape.bounding_box()).width() - clip.width()).abs() < 0.01
                && transform.transform_rect_bbox(shape.bounding_box()).contains(clip.center()))
    }));

    let send = |ui: &mut TreeTester<Demo>, phase| {
        let event = pointer_events::event(
            phase,
            Point { x: 24., y: 18. },
            Some(PointerButton::Primary),
            u32::from(phase == PointerPhase::Down),
            Modifiers::empty(),
        );
        ui.source.dispatch(&mut ui.text, event);
        ui.frame();
    };
    let focus_ring = |ui: &TreeTester<Demo>| {
        let focus = resolve_color(ui.source.tree.theme(), Color::Focus);
        ui.scene.flattened().commands.iter().any(|cmd| {
            matches!(cmd, PaintCommand::Stroke { style, brush: Brush::Solid(color), .. }
                if style.width == 2. && *color == focus)
        })
    };
    send(&mut ui, PointerPhase::Down);
    let pressed_color = resolve_color(ui.source.tree.theme(), Color::ControlPressed);
    assert!(ui.scene.flattened().commands.iter().any(|cmd| {
        matches!(cmd, PaintCommand::Fill { brush: Brush::Solid(color), shape, transform, .. }
            if *color == pressed_color
            && shape.contains(transform.inverse() * action.center()))
    }));
    assert!(!focus_ring(&ui));
    send(&mut ui, PointerPhase::Up);
    let target = ui.find("Action").unwrap().id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target })
    );
    ui.frame();
    assert!(focus_ring(&ui));

    ui.source.update(|view| view.locked = true);
    ui.frame();
    assert_eq!(ui.semantics().focus, None);
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target })
    );
}

#[test]
fn axis_padding_animates_with_virtual_clock_without_redeclaring_view() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(400., 300.));
    ui.source.update(|view| view.roomy = true);
    ui.frame();
    let calls = ui.view().calls;
    assert_eq!(bounds(&ui, "Action").x0, 12.);
    ui.advance(Duration::from_millis(120));
    assert_eq!(bounds(&ui, "Action").x0, 22.);
    ui.advance(Duration::from_millis(120));
    assert_eq!(bounds(&ui, "Action").x0, 32.);
    assert_eq!(ui.view().calls, calls);
}
