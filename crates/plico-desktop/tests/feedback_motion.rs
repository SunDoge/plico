use std::time::Duration;

use kurbo::Shape;
use plico::{Direction, DisplayPreferences, Easing};
use plico_renderer::{FrameSource, PaintCommand, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Feedback {
    checked: bool,
    declarations: usize,
    direction: Direction,
}

impl TreeView for Feedback {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        column().align(Align::Start).show(ui, |ui| {
            switch("Toggle", &mut self.checked)
                .direction(self.direction)
                .show(ui);
        });
    }
}

fn knob(test: &TreeTester<Feedback>) -> f64 {
    test.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Fill {
                transform,
                shape,
                brush: peniko::Brush::Solid(color),
                ..
            } if *color == peniko::Color::WHITE && shape.bounding_box().width() == 16. => {
                Some((*transform * shape.bounding_box().center()).x)
            }
            _ => None,
        })
        .expect("expected switch thumb fill")
}

fn click(test: &mut TreeTester<Feedback>) {
    let target = test
        .semantics()
        .node_by_role(SemanticRole::Switch, "Toggle", None)
        .unwrap()
        .id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target })
    );
    test.frame();
}

#[test]
fn toggle_thumb_moves_on_host_clock_and_reverses_without_a_jump() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut test = TreeTester::with_viewport(
            Feedback {
                direction,
                ..Default::default()
            },
            Size::new(300., 100.),
        );
        let origin = knob(&test);
        click(&mut test);
        assert_eq!(knob(&test), origin);
        let declarations = test.view().declarations;
        test.advance(Duration::from_millis(70));
        let travel = if direction == Direction::Ltr {
            16.
        } else {
            -16.
        };
        let middle = knob(&test);
        assert!((middle - (origin + travel * Easing::EaseOut.sample(0.5))).abs() < 0.001);
        assert_eq!(test.view().declarations, declarations);
        assert!(test.source.tree.last_paint_runs() > 0);
        assert_eq!(test.source.tree.last_layout_runs(), 0);
        click(&mut test);
        assert_eq!(knob(&test), middle);
        test.advance(Duration::from_millis(35));
        assert!((knob(&test) - origin).abs() < (middle - origin).abs());
        assert_ne!(knob(&test), origin);
        test.advance(Duration::from_millis(105));
        assert_eq!(knob(&test), origin);
        assert!(!test.frame_pending());
    }
}

#[test]
fn reduced_motion_snaps_interaction_feedback_and_stops_clock_requests() {
    let mut test = TreeTester::with_viewport(Feedback::default(), Size::new(300., 100.));
    let origin = knob(&test);
    click(&mut test);
    test.advance(Duration::from_millis(70));
    test.source
        .tree
        .set_display_preferences(DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    test.frame();
    assert_eq!(knob(&test), origin + 16.);
    assert!(!test.frame_pending());
    click(&mut test);
    assert_eq!(knob(&test), origin);
    assert!(!test.frame_pending());
}
