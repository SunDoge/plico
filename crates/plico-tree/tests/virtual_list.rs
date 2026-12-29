use plico_tree::testing::prelude::*;

#[path = "virtual_list/grid.rs"]
mod grid;

const ROW_HEIGHT: f32 = 30.;
const VIEWPORT_HEIGHT: f32 = 180.;

#[derive(Default)]
struct List {
    count: usize,
    reveal: Option<usize>,
    declarations: usize,
    clicked: Option<usize>,
    split: bool,
}

impl TreeView for List {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        if self.split {
            row().size_full().show(ui, |ui| {
                box_().width(224.).shrink(0.).show(ui);
                column().grow(1.).show(ui, |ui| self.list(ui));
            });
        } else {
            self.list(ui);
        }
    }
}

impl List {
    #[rustfmt::skip]
    fn list(&mut self, ui: &mut Ui<'_>) {
        each(0..self.count).item_height(ROW_HEIGHT).height(VIEWPORT_HEIGHT).reveal(self.reveal).show(ui, |ui, index| {
            button(format!("Row {index}")).size(FULL, 24.).on_click(|| self.clicked = Some(index)).show(ui);
        });
    }
}

fn mount(reveal: Option<usize>) -> TreeTester<List> {
    TreeTester::with_viewport(
        List {
            count: 100_000,
            reveal,
            ..Default::default()
        },
        (240., VIEWPORT_HEIGHT),
    )
}

fn wheel<V: TreeView>(test: &mut TreeTester<V>, delta_y: f64) {
    test.source.prepare_for_event(&mut test.text).unwrap();
    test.handle_event(UiEvent::scroll_pixels(
        Point { x: 20., y: 20. },
        [0., delta_y],
    ))
    .assert_handled();
}

#[test]
fn input_flush_mounts_the_new_window_before_the_next_pointer_event() {
    let mut test = mount(None);
    let row = test.expect("Row 2");
    let declarations = test.view().declarations;
    wheel(&mut test, 5.);
    test.frame();
    assert_eq!(test.view().declarations, declarations);
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    let after = test.expect("Row 2");
    assert_eq!(after.id, row.id);
    assert_eq!(after.bounds[1], row.bounds[1] - 5.);

    wheel(&mut test, 1_495.);
    assert_eq!(test.view().declarations, declarations);
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.view().declarations, declarations + 1);

    // Host input can arrive twice before it renders another frame.
    for event in UiEvent::click(Point::new(20., 70.)) {
        test.source.prepare_for_event(&mut test.text).unwrap();

        test.handle_event(event).assert_handled();
    }
    test.frame();
    assert_eq!(test.view().clicked, Some(52));
    assert!(!test.has_text("Row 2"));
    assert_eq!(test.expect("Row 52").bounds[1], 60.);
    assert!(test.semantics().nodes.len() < 32);
}

#[test]
fn reveal_and_truncation_recompute_the_window_in_the_same_frame() {
    let mut test = mount(Some(99_999));
    assert_eq!(test.view().declarations, 1);
    assert_eq!(test.expect("Row 99999").bounds[1], 150.);
    assert!(!test.has_text("Row 0"));

    test.update(|list| {
        list.count = 80;
        list.reveal = None;
    });
    assert_eq!(test.view().declarations, 2);
    assert_eq!(test.expect("Row 79").bounds[1], 150.);
    assert!(!test.has_text("Row 99999"));

    test.update(|list| list.reveal = Some(0));
    assert_eq!(test.view().declarations, 3);
    assert_eq!(test.expect("Row 0").bounds[1], 0.);
    assert!(!test.has_text("Row 79"));
}

#[test]
fn a_large_wheel_delta_replaces_the_visible_rows_without_mounting_the_list() {
    let mut test = mount(None);
    let row_zero = |test: &TreeTester<List>| {
        test.source
            .tree
            .find_widget::<plico_tree::widgets::ButtonWidget>(|button| button.label == "Row 0")
    };
    assert!(row_zero(&test).is_some());

    wheel(&mut test, 5_000.);
    test.frame();

    // A 5,000 px displacement lands partway into row 166 at 30 px per row.
    let row = test.expect("Row 167");
    assert_eq!(row.bounds[1], 10.);
    assert!(row_zero(&test).is_none());
    assert!(test.semantics().nodes.len() < 32);
}

#[test]
fn growing_split_column_keeps_virtual_list_geometry_and_scrollbar_finite() {
    use plico::drawing::Shape;

    let mut ui = TreeTester::with_viewport(
        List {
            count: 2_048,
            split: true,
            ..Default::default()
        },
        (960., 740.),
    );
    let row = ui.expect("Row 0");
    assert_eq!([row.bounds[0], row.bounds[2]], [224., 960.]);
    ui.dispatch_event(UiEvent::mouse_move(Point::new(260., 30.)));
    let scene = ui.scene.flattened();
    let mut thumb = None;
    for command in &scene.commands {
        if let PaintCommand::Fill {
            shape, transform, ..
        } = command
        {
            let rect = transform.transform_rect_bbox(shape.bounding_box());
            assert!(rect.is_finite(), "{rect:?}");
            if rect.width() == 6. && rect.height() == 24. {
                thumb = Some(rect);
            }
        }
    }
    assert_eq!(thumb.unwrap().x1, 957.);

    ui.dispatch_event(UiEvent::scroll_pixels(
        Point { x: 250., y: 20. },
        [0., 3_200.],
    ))
    .assert_handled();
    assert!(!ui.has_text("Row 0"));
    assert!(ui.has_text("Row 107"));
}

#[test]
fn virtual_cards_reuse_intrinsic_measurements_at_row_boundary() {
    #[rustfmt::skip]
    fn card(ui: &mut Ui<'_>, index: usize, slot: i32) {
        column().key(slot).size(176., 220.).padding(1.).show(ui, |ui| {
            let cover = column().size(FULL, 156.).child(box_().size_full().background(Color::Control));
            button_base(format!("Card {index}/{slot}")).size(FULL, 156.).child(cover).show(ui);
            column().width_full().grow(1.).padding(10.).gap(6.).show(ui, |ui| {
                text("Example game").ellipsis(true).show(ui);
                row().width_full().gap(6.).show(ui, |ui| {
                    text("Last played yesterday").grow(1.).ellipsis(true).show(ui);
                    text("1 hour").show(ui);
                });
            });
        });
    }

    #[rustfmt::skip]
    fn library(ui: &mut Ui<'_>) {
        row().size_full().show(ui, |ui| {
            box_().width(180.).shrink(0.).show(ui);
            column().size(780., FULL).padding(16.).show(ui, |ui| {
                text("Library").font_size(24.).show(ui);
                each(0..2048).item_height(224.).height(660.).show(ui, |ui, index| {
                    row().size(FULL, 220.).gap(12.).show(ui, |ui| {
                        for slot in 0..4 {
                            card(ui, index, slot);
                        }
                    });
                });
            });
        });
    }

    let mut ui = TreeTester::render((960., 740.), library);
    let before = ui.expect("Card 2/0");
    ui.send_event(UiEvent::scroll_pixels(Point::new(350., 220.), [0., 898.]));
    let moved = ui.expect("Card 2/0");
    assert_eq!(before.id, moved.id);
    assert_eq!(moved.bounds[1], before.bounds[1] - 898.);
    assert!(ui.find("Card 8/0").is_some());
    let layout_runs = ui.source.tree.last_layout_runs();
    assert!(
        layout_runs < 4_000,
        "{layout_runs} layouts across one virtual window"
    );
}

#[test]
fn wheel_input_updates_geometry_without_projecting_semantics_per_event() {
    let mut test = mount(None);
    let original = test.semantics();
    test.source.set_semantics_enabled(true);
    assert!(std::sync::Arc::ptr_eq(&original, &test.semantics()));
    let y = test.expect("Row 2").bounds[1];
    wheel(&mut test, 5.);
    let next = UiEvent::scroll_pixels(Point::new(20., 20.), [0., 5.]);
    test.source
        .prepare_for_input(&mut test.text, &next)
        .unwrap();
    assert!(test.source.semantic_snapshot().is_none());
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.expect("Row 2").bounds[1], y - 5.);
    test.handle_event(next).assert_handled();
    test.frame();
    assert_eq!(test.expect("Row 2").bounds[1], y - 10.);
}

struct Builds {
    names: Vec<String>,
    mounted: usize,
    fixed: bool,
}

impl TreeView for Builds {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.mounted = 0;
        let items = each(&self.names).key(|name| name.as_str()).when(self.fixed, |items| {
            items.item_height(30.).height(180.).overscan(0)
        });
        items.show(ui, |ui, name| {
            self.mounted += 1;
            let height = if self.fixed || name.ends_with('0') { 30. } else { 40. };
            column().height(height).child(text(name.as_str())).show(ui);
        });
    }
}

fn builds(fixed: bool) -> TreeTester<Builds> {
    TreeTester::with_viewport(
        Builds {
            names: (0..10_000).map(|n| format!("Build {n}")).collect(),
            mounted: 0,
            fixed,
        },
        (240., 180.),
    )
}

#[test]
fn each_preserves_business_identity_and_only_visits_the_fixed_window() {
    let mut test = builds(true);
    let before = test.expect("Build 2");
    test.update(|view| view.names.swap(1, 2));
    let moved = test.expect("Build 2");
    assert_eq!(before.id, moved.id);
    assert_eq!(before.bounds[1] - moved.bounds[1], 30.);
    wheel(&mut test, 3005.);
    test.frame();
    assert!(test.find("Build 2").is_none());
    assert!(test.find("Build 100").is_some());
    assert_eq!(test.view().mounted, 7);
    test.update(|view| view.names.clear());
    assert_eq!(test.view().mounted, 0);
}

#[test]
fn each_measures_mixed_rows_and_tracks_the_parent_viewport() {
    let mut test = builds(false);
    let y = |test: &mut TreeTester<Builds>, name| test.expect(name).bounds[1];
    assert_eq!(y(&mut test, "Build 1") - y(&mut test, "Build 0"), 30.);
    assert_eq!(y(&mut test, "Build 2") - y(&mut test, "Build 1"), 40.);
    let mounted = test.view().mounted;
    test.resize(240, 600);
    test.frame();
    assert!(test.view().mounted > mounted);
    assert!(test.find("Build 14").is_some());
    wheel(&mut test, 3000.);
    test.frame();
    assert!(test.find("Build 0").is_none());
    assert!((15..32).contains(&test.view().mounted));
}

#[test]
fn each_reuses_overscan_on_direction_changes_and_refills_on_large_jumps() {
    struct Orders {
        ids: Vec<usize>,
        fixed: bool,
        declarations: usize,
    }
    impl TreeView for Orders {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.declarations += 1;
            let list = each(&self.ids).when(self.fixed, |list| list.item_height(30.));
            list.show(ui, |ui, id| {
                column()
                    .height(30.)
                    .child(text(format!("Order {id}")))
                    .show(ui);
            });
        }
    }
    for fixed in [true, false] {
        let mut test = TreeTester::with_viewport(
            Orders {
                ids: (0..3000).collect(),
                fixed,
                declarations: 0,
            },
            (240., 180.),
        );
        test.frame();
        let before = test.expect("Order 3");
        let declarations = test.view().declarations;
        for delta in [48., -16.] {
            wheel(&mut test, delta);
            test.frame();
        }
        assert_eq!(test.view().declarations, declarations);
        let moved = test.expect("Order 3");
        assert_eq!(before.id, moved.id);
        assert_eq!(before.bounds[1] - moved.bounds[1], 32.);
        wheel(&mut test, 3000.);
        test.frame();
        assert!(test.view().declarations > declarations);
        assert!(test.find("Order 3").is_none());
        wheel(&mut test, -4000.);
        test.frame();
        assert!(test.find("Order 0").is_some());
    }
}

struct Dashboard {
    ids: Vec<usize>,
    header: f32,
    measured: bool,
}

impl TreeView for Dashboard {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        scroll().size_full().show(ui, |ui| {
            column().width_full().show(ui, |ui| {
                box_().height(self.header).show(ui);
                each(&self.ids).key(|id| *id).item_height(30.).show(ui, |ui, id| {
                    text(format!("A {id}")).show(ui);
                });
                column().height(60.).child(text("Divider")).show(ui);
                ui.memo(self.measured, |ui| {
                    let list = each(&self.ids);
                    let list = if self.measured { list } else { list.item_height(30.) };
                    list.show(ui, |ui, id| {
                        column().height(if self.measured && id % 2 == 1 { 40. } else { 30. })
                            .child(text(format!("B {id}"))).show(ui);
                    });
                });
                column().height(60.).child(text("Footer")).show(ui);
            });
        });
    }
}

#[test]
fn embedded_lists_share_one_viewport_across_headers_and_memo_boundaries() {
    use plico_tree::widgets::ScrollAxis;
    let mut t = TreeTester::with_viewport(
        Dashboard {
            ids: (0..3000).collect(),
            header: 90.,
            measured: false,
        },
        (240., 180.),
    );
    assert_eq!(t.scroll_offsets(ScrollAxis::Vertical), [0.]);
    assert_eq!(t.expect("A 0").bounds[1], 90.);
    assert!(!t.has_text("A 30"));
    assert!(!t.has_text("B 0"));
    wheel(&mut t, 90_030.);
    t.frame();
    assert_eq!(t.expect("A 2999").bounds[1], 30.);
    assert_eq!(t.expect("Divider").bounds[1], 60.);
    assert_eq!(t.expect("B 0").bounds[1], 120.);
    assert!(!t.has_text("A 0"));
    wheel(&mut t, 90000.);
    t.frame();
    assert!(t.has_text("B 2999"));
    assert_eq!(t.expect("Footer").bounds[1], 120.);
    wheel(&mut t, -200000.);
    t.frame();
    t.update(|v| v.header = 300.);
    assert!(!t.has_text("A 0"));
    t.resize(240, 600);
    assert_eq!(t.expect("A 0").bounds[1], 300.);
    assert!(t.has_text("A 9"));
}

#[test]
fn embedded_measured_rows_reuse_the_outer_offset() {
    let mut t = TreeTester::with_viewport(
        Dashboard {
            ids: (0..100).collect(),
            header: 60.,
            measured: true,
        },
        (240., 180.),
    );
    wheel(&mut t, 3120.);
    t.frame();
    assert_eq!(t.expect("B 1").bounds[1], 30.);
    assert_eq!(t.expect("B 2").bounds[1], 70.);
    wheel(&mut t, 350.);
    t.frame();
    assert!(t.has_text("B 10"));
    assert!(!t.has_text("B 0"));
    wheel(&mut t, -350.);
    t.frame();
    assert_eq!(t.expect("B 2").bounds[1], 70.);
}

#[test]
fn embedded_rows_recover_from_truncation_and_keep_explicit_viewports_independent() {
    use plico_tree::widgets::ScrollAxis;
    #[component]
    #[rustfmt::skip]
    fn show(ids: &mut Vec<usize>, ui: &mut Ui<'_>) {
        scroll().size_full().show(ui, |ui| {
            each(ids.as_slice()).item_height(30.).show(ui, |ui, id| {
                text(format!("Record {id}")).show(ui);
            });
            each(ids.as_slice()).height(90.).item_height(30.).show(ui, |ui, id| {
                text(format!("Inner {id}")).show(ui);
            });
        });
    }
    let mut t = TreeTester::render_with((240., 180.), (0..1000).collect(), show);
    wheel(&mut t, 15000.);
    t.frame();
    assert!(t.has_text("Record 500"));
    t.update(|v| v.model.truncate(5));
    assert_eq!(t.scroll_offsets(ScrollAxis::Vertical).len(), 2);
    t.assert_texts(&["Record 4", "Inner 0"]);
    t.update(|v| v.model.clear());
    assert_eq!(t.scroll_offsets(ScrollAxis::Vertical), [0., 0.]);
    t.update(|v| v.model.extend(0..1000));
    assert!(t.has_text("Record 0"));
    assert!(!t.has_text("Record 500"));
}

#[test]
fn embedded_short_measured_rows_cover_first_frame() {
    #[component]
    fn show(ui: &mut Ui<'_>) {
        scroll().size_full().show(ui, |ui| {
            each(&[(); 1000]).show(ui, |ui, _| {
                box_().height(16.).show(ui);
            });
        });
    }
    let t = TreeTester::render((240., 640.), show);
    assert!(!t.frame_pending());
}

#[test]
fn each_indexed_reveals_a_grouped_slice_without_a_viewport_observer() {
    struct Groups {
        names: Vec<String>,
        reveal: Option<usize>,
    }
    impl TreeView for Groups {
        #[component]
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                box_().height(40.).shrink(0.).show(ui);
                each(&self.names).key(|name| name.as_str()).estimated_item_height(30.).reveal(self.reveal.take())
                    .show_indexed(ui, |ui, i, name| {
                    if i.is_multiple_of(10) {
                        row().height(20.).child(text(format!("Group {}", i / 10))).show(ui);
                    }
                    row().height(28.).child(text(name.as_str())).show(ui);
                });
            });
        }
    }
    let mut t = TreeTester::with_viewport(
        Groups {
            names: (0..1000).map(|i| format!("Entry {i}")).collect(),
            reveal: Some(950),
        },
        (240., 220.),
    );
    assert!(!t.has_text("Entry 0"));
    assert!(t.has_text("Group 95"));
    let bounds = t.expect("Entry 950").bounds;
    assert!(bounds[1] >= 40. && bounds[3] <= 220., "{bounds:?}");
    t.update(|view| view.reveal = Some(0));
    assert_eq!(t.expect("Group 0").bounds[1], 40.);
}

#[test]
fn each_range_keeps_a_dragged_row_outside_the_reported_window() {
    #[derive(Default)]
    struct Drag {
        mounted: Vec<usize>,
        range: std::ops::Range<usize>,
    }
    impl TreeView for Drag {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.mounted.clear();
            let (_, range) = each(100..1_000_100)
                .item_height(30.)
                .keep_row(Some(2))
                .show_with_range(ui, |_, n| self.mounted.push(n));
            self.range = range;
        }
    }
    let mut t = TreeTester::with_viewport(Drag::default(), (240., 180.));
    assert_eq!(t.view().mounted.len(), t.view().range.len());
    wheel(&mut t, 3000.);
    t.frame();
    assert_eq!(t.view().mounted[0], 102);
    assert!(t.view().range.contains(&100));
    assert_eq!(t.view().mounted[1], 100 + t.view().range.start);
    assert_eq!(t.view().mounted.len(), t.view().range.len() + 1);
}

#[test]
fn each_reveals_in_the_enclosing_scroll_after_a_header() {
    #[component]
    #[rustfmt::skip]
    fn show(ui: &mut Ui<'_>) {
        scroll().size_full().show(ui, |ui| {
            box_().height(70.).show(ui);
            each(0..1000).item_height(30.).reveal(Some(500)).show(ui, |ui, i| {
                text(format!("Entry {i}")).show(ui);
            });
        });
    }
    let t = TreeTester::render((240., 180.), show);
    assert_eq!(
        t.scroll_offsets(ScrollAxis::Vertical),
        [70. + 501. * 30. - 180.]
    );
    assert_eq!(t.expect("Entry 500").bounds[1], 150.);
}

#[test]
fn keyed_moves_only_schedule_frames_when_enabled() {
    struct Moves {
        names: [&'static str; 2],
        animate: bool,
    }
    impl TreeView for Moves {
        #[component]
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let rows = each(&self.names).key(|name| *name).item_height(30.)
                .when(self.animate, |rows| rows.animate_moves(Animation::SMOOTH));
            rows.show(ui, |ui, name| {
                text(*name).show(ui);
            });
        }
    }
    for animate in [false, true] {
        let mut t = TreeTester::with_viewport(
            Moves {
                names: ["A", "B"],
                animate,
            },
            (240., 180.),
        );
        let first = t.expect("A");
        t.update(|v| v.names.swap(0, 1));
        assert_eq!(t.frame_pending(), animate);
        if animate {
            t.advance(Duration::from_millis(50));
            let dy = t.expect("A").bounds[1] - first.bounds[1];
            assert!(dy > 0. && dy < 30., "dy={dy}");
            for _ in 0..120 {
                if !t.frame_pending() {
                    break;
                }
                t.advance(Duration::from_millis(16));
            }
        }
        let last = t.expect("A");
        assert_eq!(first.id, last.id);
        assert_eq!(last.bounds[1] - first.bounds[1], 30.);
        assert!(!t.frame_pending());
    }
}

#[test]
fn sparse_height_hints_cover_unmounted_rows_and_yield_to_measurements() {
    #[component]
    #[rustfmt::skip]
    fn show(ui: &mut Ui<'_>) {
        each(0..100).height(180.).estimated_item_height(30.)
            .item_height_hints(&[(0, 40.), (80, 50.)]).show(ui, |ui, i| {
                box_().height(if i == 0 || i == 80 { 50. } else { 30. }).show(ui);
            });
    }
    let mut t = TreeTester::render((240., 180.), show);
    for _ in 0..2 {
        let (_, _, range) = t.scroll_viewports(ScrollAxis::Vertical)[0];
        assert_eq!(range, 3000. + 40. - 180.);
        t.update(|_| {});
    }
}
