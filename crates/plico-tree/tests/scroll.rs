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

#[test]
fn keyboard_focus_reveals_a_button_in_a_horizontal_view_inside_a_vertical_view() {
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
                            .axis(ScrollAxis::Horizontal)
                            .size(220., 100.)
                            .aria_label("Inner")
                            .show(ui, |ui| {
                                box_().width(300.).show(ui);
                                button("Target").focus_ring_offset(3.).show(ui);
                                box_().width(240.).show(ui);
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
    let outer = semantics
        .node_by_role(SemanticRole::Group, "Outer", None)
        .unwrap();
    let inner = semantics
        .node_by_role(SemanticRole::Group, "Inner", None)
        .unwrap();
    assert_eq!(semantics.focus, Some(target.id));
    assert_eq!(target.bounds[3] + 5., outer.bounds[3]);
    assert_eq!(target.bounds[2] + 5., inner.bounds[2]);
}

#[test]
fn shift_wheel_routes_vertical_deltas_to_the_horizontal_axis() {
    use plico_tree::widgets::ScrollWidget;

    struct View;
    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll()
                .axis(ScrollAxis::Horizontal)
                .size(300., 120.)
                .show(ui, |ui| {
                    box_().width(800.).show(ui);
                });
        }
    }

    let mut ui = TreeTester::with_viewport(View, Size::new(300., 120.));
    let id = ui
        .source
        .tree
        .find_widget::<ScrollWidget>(|_| true)
        .unwrap();
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Wheel(WheelEvent {
            position: Point { x: 150., y: 30. },
            delta_x: 0.,
            delta_y: 40.,
            delta_mode: WheelDeltaMode::Line,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::SHIFT,
        }),
    );
    ui.frame();
    let scroll = ui
        .source
        .tree
        .mounted_widget(id)
        .unwrap()
        .as_any()
        .downcast_ref::<ScrollWidget>()
        .unwrap();
    assert_eq!(scroll.offset(), 40.);
}

#[test]
fn declared_offsets_clamp_to_layout_and_remain_after_the_command_is_removed() {
    use plico_tree::widgets::ScrollWidget;

    struct View {
        width: f32,
        offset: Option<f32>,
    }

    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let viewport = scroll().axis(ScrollAxis::Horizontal).size(200., 100.);
            let viewport = if let Some(offset) = self.offset {
                viewport.scroll_to(offset)
            } else {
                viewport
            };
            viewport.show(ui, |ui| box_().width(self.width).show(ui));
        }
    }

    let mut tester = TreeTester::with_viewport(
        View {
            width: 500.,
            offset: Some(700.),
        },
        Size::new(200., 100.),
    );
    let id = tester
        .source
        .tree
        .find_widget::<ScrollWidget>(|scroll| scroll.offset() == 300.)
        .unwrap();

    tester.source.update(|view| {
        view.offset = Some(125.5);
        view.width = 350.;
    });
    tester.frame();
    assert_eq!(
        tester
            .source
            .tree
            .find_widget::<ScrollWidget>(|scroll| scroll.offset() == 125.5),
        Some(id)
    );

    tester.source.update(|view| view.offset = None);
    tester.frame();
    assert_eq!(
        tester
            .source
            .tree
            .find_widget::<ScrollWidget>(|scroll| scroll.offset() == 125.5),
        Some(id)
    );

    tester.source.update(|view| view.width = 180.);
    tester.frame();
    assert_eq!(
        tester
            .source
            .tree
            .find_widget::<ScrollWidget>(|scroll| scroll.offset() == 0.),
        Some(id)
    );
}

#[test]
fn zoomed_content_pans_to_both_edges_and_restores_the_fit_on_reset() {
    struct View {
        zoom: f32,
        position: f32,
    }

    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll()
                .size(200., 120.)
                .border(2., Color::Border)
                .zoomed_content(2., self.zoom, self.position)
                .show(ui, |ui| text("picture").show(ui));
        }
    }

    let mut tester = TreeTester::with_viewport(
        View {
            zoom: 2.,
            position: 0.,
        },
        Size::new(200., 120.),
    );
    let left = tester.text_bounds("picture").unwrap();
    assert_eq!((left.x0, left.width(), left.height()), (2., 392., 196.));

    tester.source.update(|view| view.position = 1.);
    tester.frame();
    let right = tester.text_bounds("picture").unwrap();
    assert_eq!(right.x1, 198.);
    assert_eq!(right.size(), left.size());

    wheel(&mut tester, 70., WheelDeltaMode::Pixel);
    assert_eq!(tester.text_bounds("picture").unwrap().y0, -68.);

    tester.source.update(|view| view.zoom = 1.);
    tester.frame();
    let fit = tester.text_bounds("picture").unwrap();
    assert_eq!(
        (fit.x0, fit.y0, fit.width(), fit.height()),
        (2., 11., 196., 98.)
    );
}
