use plico_renderer::{
    GesturePhase, Modifiers, Point, SemanticRole, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

fn wheel<V: TreeView>(ui: &mut TreeTester<V>, delta_y: f64, delta_mode: WheelDeltaMode) {
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Wheel(WheelEvent {
            position: Point { x: 30., y: 60. },
            delta_x: 0.,
            delta_y,
            delta_mode,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }),
    );
    ui.frame();
}

#[test]
fn visibility_only_redeclares_when_an_observed_threshold_changes() {
    #[derive(Default)]
    struct View {
        declarations: usize,
        visible: bool,
    }

    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.declarations += 1;
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(240., 120.).show(ui, |ui| {
                    box_().height(144.).show(ui);
                    column().width_full().height(80.).show(ui, |ui| {
                        self.visible = ui.in_view(0.5, Edges::all(0.));
                    });
                    box_().height(140.).show(ui);
                });
            });
        }
    }

    let mut ui = TreeTester::new(View::default());
    let declarations = ui.view().declarations;
    assert!(!ui.view().visible);
    wheel(&mut ui, 50., WheelDeltaMode::Line);
    assert!(!ui.view().visible);
    assert_eq!(ui.view().declarations, declarations);
    wheel(&mut ui, 14., WheelDeltaMode::Pixel);
    assert!(ui.view().visible);
    assert_eq!(ui.view().declarations, declarations + 1);
    wheel(&mut ui, 20., WheelDeltaMode::Pixel);
    assert!(ui.view().visible);
    assert_eq!(ui.view().declarations, declarations + 1);
}

#[test]
fn keyboard_focus_reveals_a_button_through_both_enclosing_scrollports() {
    struct View;
    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                scroll()
                    .size(280., 160.)
                    .aria_label("Outer")
                    .show(ui, |ui| {
                        box_().height(220.).show(ui);
                        scroll()
                            .size(220., 100.)
                            .aria_label("Inner")
                            .show(ui, |ui| {
                                box_().height(140.).show(ui);
                                button("Target").focus_ring_offset(3.).show(ui);
                                box_().height(140.).show(ui);
                            });
                        box_().height(220.).show(ui);
                    });
            });
        }
    }

    let mut ui = TreeTester::with_viewport(View, Size::new(360., 240.));
    ui.press_key("Tab");
    let semantics = ui.semantics();
    let target = semantics
        .node_by_role(SemanticRole::Button, "Target", None)
        .unwrap();
    assert_eq!(semantics.focus, Some(target.id));
    for label in ["Outer", "Inner"] {
        let viewport = semantics
            .node_by_role(SemanticRole::Group, label, None)
            .unwrap();
        assert_eq!(target.bounds[3] + 5., viewport.bounds[3], "{label}");
        assert!(target.bounds[1] > viewport.bounds[1]);
    }
}
