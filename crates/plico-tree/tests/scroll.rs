mod scroll {
    pub(super) mod pointer_input;
    pub(super) mod presentation;
    pub(super) mod snapping;
    pub(super) mod virtual_list;
    pub(super) mod wheel_motion;
}

use plico_tree::testing::prelude::*;

// Inspect the visible 6-DIP thumbs produced by the test scrollports.
fn painted_thumb(scene: &Scene, axis: ScrollAxis) -> Option<(kurbo::Rect, f32)> {
    let scene = scene.flattened();
    let mut thumbs = scene.commands.iter().filter_map(|command| {
        let PaintCommand::Fill {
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
    ui.dispatch_event(UiEvent::scroll(
        Point::new(30., 60.),
        [0., delta_y],
        delta_mode,
    ));
}

fn line_or_pixel_wheel(delta_y: f64, mode: WheelDeltaMode) -> UiEvent {
    UiEvent::scroll(Point::new(20., 20.), [0., delta_y], mode)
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
                    column().size(FULL, 80.).show(ui, |ui| {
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

fn reveal_nested(axis: ScrollAxis) -> std::sync::Arc<SemanticSnapshot> {
    #[rustfmt::skip]
    fn nested_viewports(axis: &mut ScrollAxis, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            scroll().size(280., 160.).aria_label("Outer").show(ui, |ui| {
                box_().height(220.).show(ui);
                scroll().axis(*axis).size(220., 100.).aria_label("Inner").show(ui, |ui| {
                    let spacer = |width| match axis {
                        ScrollAxis::Vertical => box_().height(140.),
                        ScrollAxis::Horizontal => box_().width(width),
                    };
                    spacer(300.).show(ui);
                    button("Target").focus_ring_offset(3.).show(ui);
                    spacer(240.).show(ui);
                });
                box_().height(220.).show(ui);
            });
        });
    }

    let mut ui = TreeTester::render_with((360., 240.), axis, nested_viewports);
    ui.press_key("Tab");
    ui.semantics()
}

#[test]
fn keyboard_focus_reveals_a_button_through_both_enclosing_scrollports() {
    let semantics = reveal_nested(ScrollAxis::Vertical);
    let target = semantics.expect_node(SemanticRole::Button, "Target");
    assert_eq!(semantics.focus, Some(target.id));
    for label in ["Outer", "Inner"] {
        let viewport = semantics.expect_node(SemanticRole::Group, label);
        assert_eq!(target.bounds[3] + 5., viewport.bounds[3], "{label}");
        assert!(target.bounds[1] > viewport.bounds[1]);
    }
}

#[test]
fn keyboard_focus_reveals_a_button_in_a_horizontal_view_inside_a_vertical_view() {
    let semantics = reveal_nested(ScrollAxis::Horizontal);
    let target = semantics.expect_node(SemanticRole::Button, "Target");
    let outer = semantics.expect_node(SemanticRole::Group, "Outer");
    let inner = semantics.expect_node(SemanticRole::Group, "Inner");
    assert_eq!(semantics.focus, Some(target.id));
    assert_eq!(target.bounds[3] + 5., outer.bounds[3]);
    assert_eq!(target.bounds[2] + 5., inner.bounds[2]);
}

#[test]
fn shift_wheel_routes_vertical_deltas_to_the_horizontal_axis() {
    use plico_tree::widgets::ScrollWidget;

    let mut ui = TreeTester::render((300., 120.), |ui| {
        scroll()
            .axis(ScrollAxis::Horizontal)
            .size(300., 120.)
            .child(box_().width(800.))
            .show(ui);
    });
    let id = ui
        .source
        .tree
        .find_widget::<ScrollWidget>(|_| true)
        .unwrap();
    ui.dispatch_without_frame(UiEvent::Wheel(
        WheelEvent::new(Point::new(150., 30.), [0., 40.], WheelDeltaMode::Line)
            .modifiers(Modifiers::SHIFT),
    ));
    ui.advance(Duration::from_millis(160));
    let scroll = ui.source.tree.get_widget::<ScrollWidget>(id).unwrap();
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
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let viewport = scroll().axis(ScrollAxis::Horizontal).size(200., 100.)
                .when_some(self.offset, |viewport, offset| viewport.scroll_to(offset));
            viewport.show(ui, |ui| box_().width(self.width).show(ui));
        }
    }

    let mut tester = TreeTester::with_viewport(
        View {
            width: 500.,
            offset: Some(700.),
        },
        (200., 100.),
    );
    let current = |tree: &plico_tree::Tree, offset| {
        tree.find_widget::<ScrollWidget>(|scroll| scroll.offset() == offset)
    };
    let id = current(&tester.source.tree, 300.).unwrap();

    tester.update(|view| {
        view.offset = Some(125.5);
        view.width = 350.;
    });
    assert_eq!(current(&tester.source.tree, 125.5), Some(id));

    tester.update(|view| view.offset = None);
    assert_eq!(current(&tester.source.tree, 125.5), Some(id));

    tester.update(|view| view.width = 180.);
    assert_eq!(current(&tester.source.tree, 0.), Some(id));
}

#[test]
fn zoomed_content_pans_to_both_edges_and_restores_the_fit_on_reset() {
    struct View {
        zoom: f32,
        position: f32,
    }

    impl TreeView for View {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().size(200., 120.).border(2., Color::Border).zoomed_content(2., self.zoom, self.position)
                .child(text("picture")).show(ui);
        }
    }

    let mut tester = TreeTester::with_viewport(
        View {
            zoom: 2.,
            position: 0.,
        },
        (200., 120.),
    );
    let left = tester.text_bounds("picture").unwrap();
    assert_eq!((left.x0, left.width(), left.height()), (2., 392., 196.));

    tester.update(|view| view.position = 1.);
    let right = tester.text_bounds("picture").unwrap();
    assert_eq!(right.x1, 198.);
    assert_eq!(right.size(), left.size());

    wheel(&mut tester, 70., WheelDeltaMode::Pixel);
    assert_eq!(tester.text_bounds("picture").unwrap().y0, -68.);

    tester.update(|view| view.zoom = 1.);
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
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().square(120.).axis(self.axis).show(ui, |ui| {
                for (label, body, color) in [
                    ("First header", "First item", 0xd8293e),
                    ("Second header", "Second item", 0x2e823d),
                ] {
                    let size = |along| match self.axis {
                        ScrollAxis::Vertical => (100., along),
                        ScrollAxis::Horizontal => (along, 100.),
                    };
                    let (w, h) = size(20.);
                    column().key(label).size(w, h).background(Color::Literal(color)).sticky_header(0.).show(ui, |ui| {
                        if button_base(label).size_full().show_children(ui, |_| {}).clicked() {
                            self.clicked = Some(label);
                        }
                    });
                    let (w, h) = size(80.);
                    button(body).key(body).size(w, h).background(Color::Literal(0x3050e0))
                        .on_click(|| self.clicked = Some(body)).show(ui);
                }
                box_().square(100.).show(ui);
            });
        }
    }

    for (axis, along) in [(ScrollAxis::Vertical, 1), (ScrollAxis::Horizontal, 0)] {
        let mut ui = TreeTester::with_viewport(
            View {
                axis,
                clicked: None,
            },
            (120., 120.),
        );
        let movement = |ui: &mut TreeTester<View>, delta| {
            let (delta_x, delta_y) = if along == 1 { (0., delta) } else { (delta, 0.) };
            let response = ui.dispatch_without_frame(UiEvent::scroll_pixels(
                Point::new(50., 50.),
                [delta_x, delta_y],
            ));
            assert!(response.handled);
            ui.frame();
            assert_eq!(ui.source.tree.last_layout_runs(), 0);
        };
        let first = ui.expect("First header");
        assert_eq!(first.bounds[along], 0.);
        movement(&mut ui, 60.);
        let pinned = ui.expect("First header");
        assert_eq!(pinned.id, first.id);
        assert_eq!(pinned.bounds[along], 0.);
        let flat = ui.scene.flattened();
        let header = peniko::Color::from_rgb8(0xd8, 0x29, 0x3e);
        let item = peniko::Color::from_rgb8(0x30, 0x50, 0xe0);
        let position = |color| {
            flat.commands.iter().position(|command| {
            matches!(command, PaintCommand::Fill { brush: peniko::Brush::Solid(fill), .. } if *fill == color)
        }).unwrap()
        };
        assert!(position(header) > position(item));
        ui.click_point(10., 10.);
        assert_eq!(ui.view().clicked, Some("First header"));

        movement(&mut ui, 30.);
        assert_eq!(ui.expect("First header").bounds[along], -10.);
        assert_eq!(ui.expect("Second header").bounds[along], 10.);
        movement(&mut ui, 20.);
        assert_eq!(ui.expect("Second header").bounds[along], 0.);
        movement(&mut ui, -110.);
        assert_eq!(ui.expect("First header").bounds[along], 0.);
        assert_eq!(ui.expect("Second header").bounds[along], 100.);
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
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.1 += 1;
            column().align(Align::Start).show(ui, |ui| {
                scroll().both_axes().direction(self.0).size(160., 120.).child(
                    column().size(360., 240.).child(button("Target").absolute(290., 190.).size(52., 30.))).show(ui);
            });
        }
    }

    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut ui = TreeTester::with_viewport(View(direction, 0), (220., 180.));
        let sign = if direction == Direction::Ltr { 1. } else { -1. };
        let declarations = ui.view().1;
        let result = ui.dispatch_without_frame(UiEvent::scroll_pixels(
            Point::new(60., 60.),
            [32. * sign, 28.],
        ));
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
            ui.dispatch_event(pointer_event(phase, x, start.y, PointerType::Mouse));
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
            ui.dispatch_event(pointer_event(phase, x, y, PointerType::Touch));
        }
        assert_eq!(ui.scroll_offsets(Horizontal), [horizontal + 12.]);
        assert_eq!(ui.scroll_offsets(Vertical), [46.]);

        ui.press_key("Tab");
        let semantics = ui.semantics();
        let target = semantics.expect_node(SemanticRole::Button, "Target");
        assert_eq!(semantics.focus, Some(target.id));
        let bounds = target.bounds;
        assert!(bounds[0] >= 0. && bounds[1] >= 0. && bounds[2] <= 160. && bounds[3] <= 120.);
    }
}

#[test]
fn scroll_repositions_only_its_subtree_with_static_siblings() {
    let view = TestView(|ui| {
        column().align(Align::Start).show(ui, |ui| {
            scroll().size(240., 120.).shrink(0.).show(ui, |ui| {
                box_().height(90.).show(ui);
                button("Target").size(120., 24.).show(ui);
                box_().height(220.).show(ui);
            });
            for key in 0..1000 {
                box_().key(key).size(200., 12.).show(ui);
            }
        });
    });

    let mut ui = TreeTester::new(view);
    let start = ui.expect("Target").bounds;
    wheel(&mut ui, 40., WheelDeltaMode::Pixel);
    assert_eq!(ui.expect("Target").bounds[1], start[1] - 40.);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_placement_visits(), 4);
    assert_eq!(
        ui.source
            .hit_test(Point { x: 30., y: 60. })
            .map(NodeId::raw),
        Some(ui.expect("Target").id)
    );
}

#[path = "scroll/multi_touch.rs"]
mod multi_touch;
