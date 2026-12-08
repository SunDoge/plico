use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, PaintCommand, Point, PointerButton, PointerEvent,
    PointerPhase, PointerProperties, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

const ROW_HEIGHT: f32 = 30.;
const VIEWPORT_HEIGHT: f32 = 180.;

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
    fn list(&mut self, ui: &mut Ui<'_>) {
        virtual_list(
            ui,
            self.count,
            ROW_HEIGHT,
            VIEWPORT_HEIGHT,
            self.reveal,
            |ui, index| {
                if button(format!("Row {index}"))
                    .height(24.)
                    .width_full()
                    .show(ui)
                    .clicked()
                {
                    self.clicked = Some(index);
                }
            },
        );
    }
}

fn mount(reveal: Option<usize>) -> TreeTester<List> {
    TreeTester::with_viewport(
        List {
            count: 100_000,
            reveal,
            declarations: 0,
            clicked: None,
            split: false,
        },
        Size::new(240., VIEWPORT_HEIGHT),
    )
}

fn wheel(test: &mut TreeTester<List>, delta_y: f64) {
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert!(
        test.source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 20., y: 20. },
                delta_x: 0.,
                delta_y,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }))
            .handled
    );
}

#[test]
fn input_flush_mounts_the_new_window_before_the_next_pointer_event() {
    let mut test = mount(None);
    let row = test.find("Row 2").unwrap();
    let declarations = test.view().declarations;
    wheel(&mut test, 5.);
    test.frame();
    assert_eq!(test.view().declarations, declarations);
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    let after = test.find("Row 2").unwrap();
    assert_eq!(after.id, row.id);
    assert_eq!(after.bounds[1], row.bounds[1] - 5.);

    wheel(&mut test, 1_495.);
    assert_eq!(test.view().declarations, declarations);
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.view().declarations, declarations + 1);

    // Host input can arrive twice before it renders another frame.
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        test.source.prepare_for_event(&mut test.text).unwrap();
        let event = UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x: 20., y: 70. },
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::empty(),
            properties: PointerProperties::default(),
        });
        assert!(test.source.handle_event(event).handled);
    }
    test.frame();
    assert_eq!(test.view().clicked, Some(52));
    assert!(!test.has_text("Row 2"));
    assert_eq!(test.find("Row 52").unwrap().bounds[1], 60.);
    assert!(test.semantics().nodes.len() < 32);
}

#[test]
fn reveal_and_truncation_recompute_the_window_in_the_same_frame() {
    let mut test = mount(Some(99_999));
    assert_eq!(test.find("Row 99999").unwrap().bounds[1], 150.);
    assert!(!test.has_text("Row 0"));

    test.source.update(|list| {
        list.count = 80;
        list.reveal = None;
    });
    test.frame();
    assert_eq!(test.find("Row 79").unwrap().bounds[1], 150.);
    assert!(!test.has_text("Row 99999"));

    test.source.update(|list| list.reveal = Some(0));
    test.frame();
    assert_eq!(test.find("Row 0").unwrap().bounds[1], 0.);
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
    let row = test.find("Row 167").unwrap();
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
            reveal: None,
            declarations: 0,
            clicked: None,
            split: true,
        },
        Size::new(960., 740.),
    );
    let row = ui.find("Row 0").unwrap();
    assert_eq!([row.bounds[0], row.bounds[2]], [224., 960.]);
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Move,
            position: Point { x: 260., y: 30. },
            button: None,
            buttons: 0,
            modifiers: Modifiers::empty(),
            properties: PointerProperties::default(),
        }),
    );
    ui.frame();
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

    assert!(
        ui.source
            .dispatch(
                &mut ui.text,
                UiEvent::Wheel(WheelEvent {
                    position: Point { x: 250., y: 20. },
                    delta_x: 0.,
                    delta_y: 3_200.,
                    delta_mode: WheelDeltaMode::Pixel,
                    phase: GesturePhase::Changed,
                    modifiers: Modifiers::empty(),
                })
            )
            .handled
    );
    ui.frame();
    assert!(!ui.has_text("Row 0"));
    assert!(ui.has_text("Row 107"));
}

#[test]
fn virtual_cards_reuse_intrinsic_measurements_at_row_boundary() {
    struct Cards;
    impl TreeView for Cards {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().size_full().show(ui, |ui| {
                box_().width(180.).shrink(0.).show(ui);
                column()
                    .width(780.)
                    .height_full()
                    .padding(16.)
                    .show(ui, |ui| {
                        text("Library").font_size(24.).show(ui);
                        virtual_list(ui, 2048, 224., 660., None, |ui, index| {
                            row().width_full().height(220.).gap(12.).show(ui, |ui| {
                                for card in 0..4 {
                                    column().key(card).size(176., 220.).padding(1.).show(
                                        ui,
                                        |ui| {
                                            button_base(format!("Card {index}/{card}"))
                                                .width_full()
                                                .height(156.)
                                                .show_children(ui, |ui| {
                                                    column().width_full().height(156.).show(
                                                        ui,
                                                        |ui| {
                                                            box_()
                                                                .size_full()
                                                                .background(Color::Control)
                                                                .show(ui);
                                                        },
                                                    );
                                                });
                                            column()
                                                .width_full()
                                                .grow(1.)
                                                .padding(10.)
                                                .gap(6.)
                                                .show(ui, |ui| {
                                                    text("Example game").ellipsis(true).show(ui);
                                                    row().width_full().gap(6.).show(ui, |ui| {
                                                        text("Last played yesterday")
                                                            .grow(1.)
                                                            .ellipsis(true)
                                                            .show(ui);
                                                        text("1 hour").show(ui);
                                                    });
                                                });
                                        },
                                    );
                                }
                            });
                        });
                    });
            });
        }
    }

    let mut ui = TreeTester::with_viewport(Cards, Size::new(960., 740.));
    let before = ui.find("Card 2/0").unwrap();
    ui.source.handle_event(UiEvent::Wheel(WheelEvent {
        position: Point { x: 350., y: 220. },
        delta_x: 0.,
        delta_y: 898.,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    }));
    ui.frame();
    let moved = ui.find("Card 2/0").unwrap();
    assert_eq!(before.id, moved.id);
    assert_eq!(moved.bounds[1], before.bounds[1] - 898.);
    assert!(ui.find("Card 8/0").is_some());
    let layout_runs = ui.source.tree.last_layout_runs();
    assert!(
        layout_runs < 4_000,
        "{layout_runs} layouts across one virtual window"
    );
}
