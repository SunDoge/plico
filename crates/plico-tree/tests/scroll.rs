#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;

mod scroll {
    pub(super) mod pointer_input;
    pub(super) mod presentation;
    pub(super) mod snapping;
    pub(super) mod wheel_motion;
}

use plico_renderer::{
    GesturePhase, Modifiers, Point, SemanticRole, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

// Inspect the visible 6-DIP thumbs produced by the test scrollports.
fn painted_thumb(scene: &plico_renderer::Scene, axis: ScrollAxis) -> Option<(kurbo::Rect, f32)> {
    let scene = scene.flattened();
    let mut thumbs = scene.commands.iter().filter_map(|command| {
        let plico_renderer::PaintCommand::Fill {
            brush: peniko::Brush::Solid(color),
            shape,
            transform,
            ..
        } = command
        else {
            return None;
        };
        let rect = transform.transform_rect_bbox(kurbo::Shape::bounding_box(shape));
        let matches_axis = match axis {
            ScrollAxis::Vertical => rect.width() == 6. && rect.height() > 6.,
            ScrollAxis::Horizontal => rect.height() == 6. && rect.width() > 6.,
        };
        matches_axis.then_some((rect, color.components[3]))
    });
    let thumb = thumbs.next();
    assert!(thumbs.next().is_none(), "multiple painted scrollbar thumbs");
    thumb
}

fn wheel<V: TreeView>(ui: &mut TreeTester<V>, delta_y: f64, delta_mode: WheelDeltaMode) {
    ui.source.dispatch(
        &mut ui.text,
        wheel_events::scroll(Point { x: 30., y: 60. }, [0., delta_y], delta_mode),
    );
    ui.frame();
}

fn line_or_pixel_wheel(delta_y: f64, mode: WheelDeltaMode) -> UiEvent {
    wheel_events::scroll(Point { x: 20., y: 20. }, [0., delta_y], mode)
}

fn vertical_offset<V: TreeView>(ui: &TreeTester<V>) -> f32 {
    ui.scroll_offsets(ScrollAxis::Vertical)[0]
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
    wheel(&mut ui, 50., WheelDeltaMode::Pixel);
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
    ui.advance(std::time::Duration::from_millis(160));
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

#[test]
fn sticky_section_headers_push_in_flow_and_keep_paint_and_input_aligned() {
    struct View {
        axis: ScrollAxis,
        clicked: Option<&'static str>,
    }

    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().size(120., 120.).axis(self.axis).show(ui, |ui| {
                for (label, body, color) in [
                    ("First header", "First item", 0xd8293e),
                    ("Second header", "Second item", 0x2e823d),
                ] {
                    let size = |along| match self.axis {
                        ScrollAxis::Vertical => (100., along),
                        ScrollAxis::Horizontal => (along, 100.),
                    };
                    let (w, h) = size(20.);
                    column()
                        .key(label)
                        .size(w, h)
                        .background(Color::Literal(color))
                        .sticky_header(0.)
                        .show(ui, |ui| {
                            if button_base(label)
                                .size_full()
                                .show_children(ui, |_| {})
                                .response
                                .clicked()
                            {
                                self.clicked = Some(label);
                            }
                        });
                    let (w, h) = size(80.);
                    if button(body)
                        .key(body)
                        .size(w, h)
                        .background(Color::Literal(0x3050e0))
                        .show(ui)
                        .clicked()
                    {
                        self.clicked = Some(body);
                    }
                }
                box_().size(100., 100.).show(ui);
            });
        }
    }

    for (axis, along) in [(ScrollAxis::Vertical, 1), (ScrollAxis::Horizontal, 0)] {
        let mut ui = TreeTester::with_viewport(
            View {
                axis,
                clicked: None,
            },
            Size::new(120., 120.),
        );
        let movement = |ui: &mut TreeTester<View>, delta| {
            let (delta_x, delta_y) = if along == 1 { (0., delta) } else { (delta, 0.) };
            let response = ui.source.dispatch(
                &mut ui.text,
                UiEvent::Wheel(WheelEvent {
                    position: Point { x: 50., y: 50. },
                    delta_x,
                    delta_y,
                    delta_mode: WheelDeltaMode::Pixel,
                    phase: GesturePhase::Changed,
                    modifiers: Modifiers::empty(),
                }),
            );
            assert!(response.handled);
            ui.frame();
            assert_eq!(ui.source.tree.last_layout_runs(), 0);
        };
        let first = ui.find("First header").unwrap();
        assert_eq!(first.bounds[along], 0.);
        movement(&mut ui, 60.);
        let pinned = ui.find("First header").unwrap();
        assert_eq!(pinned.id, first.id);
        assert_eq!(pinned.bounds[along], 0.);
        let flat = ui.scene.flattened();
        let header = peniko::Color::from_rgb8(0xd8, 0x29, 0x3e);
        let item = peniko::Color::from_rgb8(0x30, 0x50, 0xe0);
        let position = |color| {
            flat.commands.iter().position(|command| {
            matches!(command, plico_renderer::PaintCommand::Fill { brush: peniko::Brush::Solid(fill), .. } if *fill == color)
        }).unwrap()
        };
        assert!(position(header) > position(item));
        ui.click_point(10., 10.);
        assert_eq!(ui.view().clicked, Some("First header"));

        movement(&mut ui, 30.);
        assert_eq!(ui.find("First header").unwrap().bounds[along], -10.);
        assert_eq!(ui.find("Second header").unwrap().bounds[along], 10.);
        movement(&mut ui, 20.);
        assert_eq!(ui.find("Second header").unwrap().bounds[along], 0.);
        movement(&mut ui, -110.);
        assert_eq!(ui.find("First header").unwrap().bounds[along], 0.);
        assert_eq!(ui.find("Second header").unwrap().bounds[along], 100.);
    }
}

#[test]
fn dual_axis_viewport_moves_both_offsets_and_drags_the_horizontal_thumb() {
    use plico::Direction;
    use plico_renderer::{
        PointerButton, PointerEvent, PointerPhase, PointerProperties, PointerType,
    };
    use plico_tree::widgets::ScrollAxis::{Horizontal, Vertical};

    struct View(Direction, usize);

    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.1 += 1;
            column().align(Align::Start).show(ui, |ui| {
                scroll()
                    .both_axes()
                    .direction(self.0)
                    .size(160., 120.)
                    .show(ui, |ui| {
                        column().size(360., 240.).show(ui, |ui| {
                            button("Target")
                                .absolute(290., 190.)
                                .size(52., 30.)
                                .show(ui);
                        });
                    });
            });
        }
    }

    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut ui = TreeTester::with_viewport(View(direction, 0), Size::new(220., 180.));
        let sign = if direction == Direction::Ltr { 1. } else { -1. };
        let declarations = ui.view().1;
        let result = ui.source.dispatch(
            &mut ui.text,
            UiEvent::Wheel(WheelEvent {
                position: Point { x: 60., y: 60. },
                delta_x: 32. * sign,
                delta_y: 28.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }),
        );
        assert!(result.handled);
        assert!(result.request_redraw);
        ui.frame();
        assert_eq!(ui.view().1, declarations);
        assert_eq!(ui.scroll_offsets(Horizontal), [32.]);
        assert_eq!(ui.scroll_offsets(Vertical), [28.]);
        assert_eq!(ui.source.tree.last_layout_runs(), 0);

        let start = painted_thumb(&ui.scene, Horizontal).unwrap().0.center();
        let pointer_event = |phase, x, y, pointer_type| {
            UiEvent::Pointer(PointerEvent {
                position: Point { x, y },
                phase,
                button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
                buttons: u32::from(phase != PointerPhase::Up),
                modifiers: Modifiers::empty(),
                properties: PointerProperties {
                    pointer_type,
                    ..Default::default()
                },
            })
        };
        for (phase, x) in [
            (PointerPhase::Down, start.x),
            (PointerPhase::Move, start.x + 20. * sign),
            (PointerPhase::Up, start.x + 20. * sign),
        ] {
            ui.source.dispatch(
                &mut ui.text,
                pointer_event(phase, x, start.y, PointerType::Mouse),
            );
            ui.frame();
        }
        let horizontal = ui.scroll_offsets(Horizontal)[0];
        assert!(horizontal > 32.);
        assert_eq!(ui.scroll_offsets(Vertical), [28.]);

        for (phase, x, y) in [
            (PointerPhase::Down, 70., 60.),
            (PointerPhase::Move, 70. - 8. * sign, 50.),
            (PointerPhase::Move, 70. - 20. * sign, 32.),
            (PointerPhase::Up, 70. - 20. * sign, 32.),
        ] {
            ui.source
                .dispatch(&mut ui.text, pointer_event(phase, x, y, PointerType::Touch));
            ui.frame();
        }
        assert_eq!(ui.scroll_offsets(Horizontal), [horizontal + 12.]);
        assert_eq!(ui.scroll_offsets(Vertical), [46.]);

        ui.press_key("Tab");
        let semantics = ui.semantics();
        let target = semantics
            .node_by_role(SemanticRole::Button, "Target", None)
            .unwrap();
        assert_eq!(semantics.focus, Some(target.id));
        let bounds = target.bounds;
        assert!(bounds[0] >= 0. && bounds[1] >= 0. && bounds[2] <= 160. && bounds[3] <= 120.);
    }
}

#[test]
fn scroll_repositions_only_its_subtree_with_static_siblings() {
    struct View;
    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(240., 120.).shrink(0.).show(ui, |ui| {
                    box_().height(90.).show(ui);
                    button("Target").width(120.).height(24.).show(ui);
                    box_().height(220.).show(ui);
                });
                for key in 0..1000 {
                    box_().key(key).size(200., 12.).show(ui);
                }
            });
        }
    }

    let mut ui = TreeTester::new(View);
    let start = ui.find("Target").unwrap().bounds;
    wheel(&mut ui, 40., WheelDeltaMode::Pixel);
    assert_eq!(ui.find("Target").unwrap().bounds[1], start[1] - 40.);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_placement_visits(), 4);
    assert_eq!(
        ui.source
            .hit_test(Point { x: 30., y: 60. })
            .map(plico_tree::NodeId::raw),
        Some(ui.find("Target").unwrap().id)
    );
}

#[path = "scroll/multi_touch.rs"]
mod multi_touch;
