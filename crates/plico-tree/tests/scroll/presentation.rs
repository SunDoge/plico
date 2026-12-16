use crate::{line_or_pixel_wheel, vertical_offset, wheel_events};

use std::time::Duration;

use plico::VirtualClock;
use plico_renderer::{
    EventResponse, FrameSource, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
    SemanticRole, UiEvent, WheelDeltaMode,
};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Demo {
    calls: usize,
    observe: bool,
    virtualized: bool,
    passive: bool,
    omit_port: bool,
    first: usize,
    clicks: usize,
    last_clicked: Option<usize>,
    feedback: Option<(f32, f32)>,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        self.feedback = None;
        if self.omit_port {
            return;
        }
        column().align(Align::Start).show(ui, |ui| {
            column().width(300.).show(ui, |ui| {
                if self.virtualized {
                    let mut first = None;
                    each(0..10_000)
                        .item_height(24.)
                        .height(240.)
                        .show(ui, |ui, index| {
                            first.get_or_insert(index);
                            text(format!("Row {index}")).show(ui);
                        });
                    self.first = first.unwrap();
                } else if self.observe {
                    scroll()
                        .key("port")
                        .height(240.)
                        .track_offset()
                        .show_with_viewport(ui, |ui, offset, max, _| {
                            self.feedback = Some((offset, max));
                            self.rows(ui);
                        });
                } else {
                    scroll()
                        .key("port")
                        .height(240.)
                        .show(ui, |ui| self.rows(ui));
                }
            });
        });
    }
}

impl Demo {
    fn rows(&mut self, ui: &mut Ui<'_>) {
        for index in 0..1000 {
            if self.passive {
                box_().key(index).width_full().height(24.).show(ui);
            } else if button(format!("Row {index}"))
                .key(index)
                .width_full()
                .height(24.)
                .min_height(24.)
                .show(ui)
                .clicked()
            {
                self.clicks += 1;
                self.last_clicked = Some(index);
            }
        }
    }
}

fn setup(observe: bool, virtualized: bool) -> (TreeTester<Demo>, VirtualClock) {
    mount(Demo {
        observe,
        virtualized,
        ..Demo::default()
    })
}

fn mount(demo: Demo) -> (TreeTester<Demo>, VirtualClock) {
    let clock = VirtualClock::default();
    let ui = TreeTester::with_clock(demo, Size::new(600., 400.), clock.clone());
    (ui, clock)
}

fn advance(ui: &mut TreeTester<Demo>, clock: &VirtualClock, millis: u64) {
    clock.advance(Duration::from_millis(millis)).unwrap();
    ui.frame();
}

fn wheel(ui: &mut TreeTester<Demo>, delta: f64) {
    let event = line_or_pixel_wheel(delta, WheelDeltaMode::Line);
    assert!(ui.source.handle_event(event).handled);
}

fn pointer(ui: &mut TreeTester<Demo>, phase: PointerPhase, position: Point) -> EventResponse {
    ui.source.prepare_for_event(&mut ui.text).unwrap();
    ui.source.handle_event(UiEvent::Pointer(PointerEvent {
        phase,
        position,
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        buttons: u32::from(phase == PointerPhase::Down),
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    }))
}

fn click_row_20(ui: &mut TreeTester<Demo>) {
    let semantics = ui.semantics();
    let [x0, y0, x1, y1] = semantics
        .node_by_role(SemanticRole::Button, "Row 20", None)
        .unwrap()
        .bounds;
    let at = Point {
        x: f64::from((x0 + x1) / 2.),
        y: f64::from((y0 + y1) / 2.),
    };
    assert!((0.0..240.0).contains(&at.y), "target must be visible");
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        assert!(pointer(ui, phase, at).handled);
    }
    ui.frame();
}

fn bar_alpha(ui: &TreeTester<Demo>) -> Option<f32> {
    crate::painted_thumb(&ui.scene, ScrollAxis::Vertical).map(|(_, alpha)| alpha)
}

fn reduce_motion(ui: &mut TreeTester<Demo>) {
    ui.source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    ui.frame();
}

#[test]
fn ordinary_scroll_moves_geometry_without_redeclaring_or_relayout() {
    let (mut test, clock) = setup(false, false);
    let calls = test.view().calls;
    wheel(&mut test, 480.);
    for _ in 0..10 {
        advance(&mut test, &clock, 16);
        assert_eq!(test.view().calls, calls);
        assert_eq!(test.source.tree.last_layout_runs(), 0);
    }
    assert_eq!(vertical_offset(&test), 480.);
    assert!(!test.source.has_anim());
    assert!(test.source.animation_deadline().is_some());
    advance(&mut test, &clock, 1001);
    assert_eq!(test.view().calls, calls);
    assert!(!test.source.has_anim());
    test.frame();
    assert_eq!(test.source.tree.last_paint_runs(), 0);
    click_row_20(&mut test);
    assert_eq!(test.view().clicks, 1);
    assert_eq!(test.view().last_clicked, Some(20));
}

#[test]
fn repeated_wheel_events_only_redeclare_when_scroll_is_observed() {
    for direct in [false, true] {
        for observe in [false, true] {
            let (mut test, clock) = setup(observe, false);
            if direct {
                reduce_motion(&mut test);
            }
            let initial_calls = test.view().calls;
            for _ in 0..8 {
                clock.advance(Duration::from_millis(16)).unwrap();
                test.source.prepare_for_event(&mut test.text).unwrap();
                let calls = test.view().calls;
                wheel(&mut test, 48.);
                test.frame();
                assert_eq!(test.view().calls - calls, usize::from(observe && direct));
                assert_eq!(test.source.tree.last_layout_runs(), 0);
            }
            if !observe {
                assert_eq!(test.view().calls, initial_calls);
            }
            advance(&mut test, &clock, 200);
            assert_eq!(vertical_offset(&test), 384.);
            if observe {
                assert_eq!(test.view().feedback, Some((384., 23_760.)));
            }
            advance(&mut test, &clock, 1001);
            assert!(!test.source.has_anim());
            test.frame();
            assert_eq!(test.source.tree.last_paint_runs(), 0);
        }
    }
}

#[test]
fn smooth_virtual_wheel_retarget_does_not_declare_twice_at_the_same_position() {
    let (mut test, clock) = setup(false, true);
    wheel(&mut test, 480.);
    clock.advance(Duration::from_millis(80)).unwrap();
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.view().first, 14);
    let calls = test.view().calls;
    wheel(&mut test, 48.);
    test.frame();
    assert_eq!(test.view().calls, calls);
    assert_eq!(test.view().first, 14);
    advance(&mut test, &clock, 160);
    assert_eq!(test.view().calls, calls + 1);
    assert_eq!(vertical_offset(&test), 528.);
    assert_eq!(test.view().first, 19);
}

#[test]
fn direct_scroll_prepares_click_geometry_and_preserves_external_updates() {
    let (mut test, _) = setup(false, false);
    reduce_motion(&mut test);
    let calls = test.view().calls;
    wheel(&mut test, 480.);
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.view().calls, calls);
    assert_eq!(vertical_offset(&test), 480.);
    click_row_20(&mut test);
    assert_eq!(test.view().clicks, 1);
    assert_eq!(test.view().last_clicked, Some(20));
    test.source.update(|view| view.clicks += 10);
    wheel(&mut test, 48.);
    let calls = test.view().calls;
    test.frame();
    assert!(test.view().calls > calls);
    assert_eq!(test.view().clicks, 11);
}

#[test]
fn direct_virtual_scroll_mounts_rows_before_the_next_event() {
    let (mut test, _) = setup(false, true);
    reduce_motion(&mut test);
    let calls = test.view().calls;
    wheel(&mut test, 480.);
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.view().calls, calls + 1);
    assert_eq!(test.view().first, 17);
    assert_eq!(vertical_offset(&test), 480.);
    assert!(test.source.semantics().nodes.len() < 50);
    test.frame();
    assert_eq!(test.view().calls, calls + 1);
}

#[test]
fn reading_scroll_geometry_invalidates_and_stops_when_no_longer_read() {
    let (mut test, clock) = setup(true, false);
    let calls = test.view().calls;
    wheel(&mut test, 480.);
    advance(&mut test, &clock, 80);
    assert_eq!(test.view().calls, calls + 1);
    assert_eq!(test.view().feedback, Some((420., 23_760.)));
    test.source.update(|view| view.observe = false);
    test.frame();
    let calls = test.view().calls;
    advance(&mut test, &clock, 80);
    assert_eq!(test.view().calls, calls);
    assert_eq!(vertical_offset(&test), 480.);
    assert_eq!(test.view().feedback, None);
}

#[test]
fn virtual_rows_are_declared_at_each_presented_position() {
    let (mut test, clock) = setup(false, true);
    let calls = test.view().calls;
    wheel(&mut test, 480.);
    advance(&mut test, &clock, 80);
    assert_eq!(test.view().calls, calls + 1);
    assert_eq!(test.view().first, 14);
    assert!(test.source.semantics().nodes.len() < 50);
    advance(&mut test, &clock, 80);
    assert_eq!(test.view().first, 17);
    assert_eq!(vertical_offset(&test), 480.);
}

#[test]
fn final_scroll_position_is_presented_even_when_an_event_hits_nothing() {
    let (mut test, clock) = setup(false, false);
    let calls = test.view().calls;
    wheel(&mut test, 480.);
    clock.advance(Duration::from_millis(160)).unwrap();
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.view().calls, calls);
    assert_eq!(vertical_offset(&test), 480.);
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    assert!(!test.source.has_anim());
    let response = pointer(&mut test, PointerPhase::Move, Point { x: 550., y: 350. });
    assert!(!response.handled);
    assert!(response.request_redraw);
    test.frame();
    assert_eq!(vertical_offset(&test), 480.);
    assert!(test.source.animation_deadline().is_some());
    assert!(test.source.tree.last_paint_runs() > 0);
    assert_eq!(test.view().calls, calls);
}

#[test]
fn scrollbar_holds_without_frames_then_fades_without_layout_or_declaration() {
    let (mut test, clock) = mount(Demo {
        passive: true,
        ..Demo::default()
    });
    let calls = test.view().calls;
    assert_eq!(bar_alpha(&test), None);
    assert_eq!(test.source.animation_deadline(), None);
    assert!(pointer(&mut test, PointerPhase::Move, Point { x: 50., y: 50. }).request_redraw);
    test.frame();
    assert_eq!(bar_alpha(&test), Some(0.5));
    assert!(!test.source.has_anim());
    assert!(test.source.animation_deadline().is_some());
    advance(&mut test, &clock, 799);
    assert!(!test.source.has_anim());
    assert_eq!(bar_alpha(&test), Some(0.5));
    advance(&mut test, &clock, 1);
    assert!(test.source.has_anim());
    advance(&mut test, &clock, 100);
    assert_eq!(bar_alpha(&test), Some(0.25));
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    assert_eq!(test.view().calls, calls);
    advance(&mut test, &clock, 100);
    assert_eq!(bar_alpha(&test), None);
    assert_eq!(test.source.animation_deadline(), None);
    assert!(!test.source.has_anim());
    wheel(&mut test, 100.);
    advance(&mut test, &clock, 160);
    assert!(test.source.animation_deadline().is_some());
    test.source.update(|view| view.omit_port = true);
    test.frame();
    assert_eq!(test.source.animation_deadline(), None);
    assert!(!test.source.has_anim());
}

#[test]
fn leaving_scroll_content_does_not_restart_a_fading_or_hidden_bar() {
    let (mut test, clock) = mount(Demo {
        passive: true,
        ..Demo::default()
    });
    let inside = Point { x: 50., y: 50. };
    let outside = Point { x: 550., y: 350. };
    for age in [900, 1000] {
        pointer(&mut test, PointerPhase::Move, inside);
        test.frame();
        assert_eq!(bar_alpha(&test), Some(0.5));
        advance(&mut test, &clock, age);
        let before = bar_alpha(&test);
        pointer(&mut test, PointerPhase::Move, outside);
        test.frame();
        assert_eq!(bar_alpha(&test), before);
        advance(&mut test, &clock, 100);
        assert_eq!(bar_alpha(&test), None);
        assert_eq!(test.source.animation_deadline(), None);
    }
}

#[test]
fn hidden_bar_passes_presses_through_and_visible_track_pins_before_fading() {
    let (mut test, clock) = setup(false, false);
    let edge = Point { x: 294., y: 12. };
    assert_eq!(bar_alpha(&test), None);
    assert!(pointer(&mut test, PointerPhase::Down, edge).handled);
    assert!(pointer(&mut test, PointerPhase::Up, edge).handled);
    test.frame();
    assert_eq!(test.view().clicks, 1);
    assert_eq!(bar_alpha(&test), Some(0.5));

    pointer(&mut test, PointerPhase::Down, edge);
    test.frame();
    pointer(&mut test, PointerPhase::Move, Point { x: 550., ..edge });
    test.frame();
    advance(&mut test, &clock, 1_200);
    assert_eq!(bar_alpha(&test), Some(0.5));
    assert_eq!(test.source.animation_deadline(), None);
    pointer(&mut test, PointerPhase::Up, edge);
    pointer(&mut test, PointerPhase::Leave, Point { x: 550., y: 350. });
    test.frame();
    advance(&mut test, &clock, 1_000);
    assert_eq!(test.view().clicks, 1);
    assert_eq!(bar_alpha(&test), None);
    assert!(!test.source.has_anim());

    reduce_motion(&mut test);
    pointer(&mut test, PointerPhase::Move, Point { x: 50., y: 50. });
    test.frame();
    assert_eq!(bar_alpha(&test), Some(0.5));
    advance(&mut test, &clock, 800);
    assert_eq!(bar_alpha(&test), None);
    assert!(!test.source.has_anim());
}

#[test]
fn scroll_feedback_observes_the_first_layout_and_stays_local_to_the_watched_port() {
    #[derive(Default)]
    struct Ports {
        reads: Vec<(f32, f32)>,
        extra: f32,
    }
    impl TreeView for Ports {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().gap(12.).show(ui, |ui| {
                scroll().size(140., 120.).track_offset().show_with_viewport(
                    ui,
                    |ui, offset, max, _| {
                        self.reads.push((offset, max));
                        box_().height(320. + self.extra).show(ui);
                    },
                );
                scroll().size(140., 120.).show(ui, |ui| {
                    box_().height(320.).show(ui);
                });
            });
        }
    }
    let mut ui =
        plico_tree::TreeTester::with_viewport(Ports::default(), plico_tree::Size::new(320., 240.));
    assert_eq!(ui.view().reads, [(0., 0.), (0., 200.)]);
    let wheel = wheel_events::scroll(Point { x: 160., y: 20. }, [0., 12.], WheelDeltaMode::Pixel);
    assert!(ui.source.dispatch(&mut ui.text, wheel).handled);
    ui.frame();
    assert_eq!(ui.view().reads, [(0., 0.), (0., 200.)]);

    ui.source.update(|ports| ports.extra = 80.);
    ui.frame();
    assert_eq!(ui.view().reads.last(), Some(&(0., 280.)));
    assert!(!ui.frame_pending());
}

#[test]
fn retained_scroll_blocks_match_fresh_paint_after_edits_and_motion() {
    #[derive(Default, Clone)]
    struct Rows {
        active: usize,
        shift: f32,
        reverse: bool,
    }

    impl TreeView for Rows {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().size(240., 180.).show(ui, |ui| {
                for slot in 0..320 {
                    let i = if self.reverse { 319 - slot } else { slot };
                    row()
                        .key(i)
                        .size(160., 20.)
                        .translate(if i == 65 { self.shift } else { 0. }, 0.)
                        .show(ui, |ui| {
                            let color = if self.active == i {
                                Color::Accent
                            } else {
                                Color::Panel
                            };
                            box_().size_full().background(color).show(ui);
                        });
                }
            });
        }
    }

    fn blocks(scene: &plico_renderer::Scene, out: &mut Vec<plico_renderer::Scene>) {
        for command in &scene.commands {
            if let plico_renderer::PaintCommand::Fragment { scene, .. } = command {
                if scene.commands.len() == 64 {
                    out.push(scene.clone());
                } else {
                    blocks(scene, out);
                }
            }
        }
    }

    let mut ui = TreeTester::new(Rows::default());
    let mut previous = Vec::new();
    for (active, shift, reverse) in [
        (63, 0., false),
        (64, 0., false),
        (64, 12., false),
        (255, 12., false),
        (255, 12., true),
        (256, 12., true),
        (1, 0., true),
    ] {
        ui.source.update(|rows| {
            *rows = Rows {
                active,
                shift,
                reverse,
            }
        });
        ui.frame();
        let fresh = TreeTester::new(ui.view().clone());
        assert!(
            ui.scene.flattened() == fresh.scene.flattened(),
            "active={active} shift={shift} reverse={reverse}"
        );
        if !reverse && active <= 64 {
            let mut current = Vec::new();
            blocks(&ui.scene, &mut current);
            assert_eq!(current.len(), 5);
            if active == 64 {
                // Moving row 65 only replaces block 1. Changing selection
                // across the 63/64 boundary previously replaced blocks 0 and 1.
                let shared: Vec<_> = current
                    .iter()
                    .zip(&previous)
                    .map(|(a, b)| a.shares_commands_with(b))
                    .collect();
                assert_eq!(shared, [shift != 0., false, true, true, true]);
            }
            previous = current;
        }
    }
    let mut fresh = TreeTester::new(ui.view().clone());
    for port in [&mut ui, &mut fresh] {
        let event = line_or_pixel_wheel(100., WheelDeltaMode::Pixel);
        assert!(port.source.dispatch(&mut port.text, event).handled);
        port.frame();
        assert_eq!(vertical_offset(port), 100.);
    }
    assert!(ui.scene.flattened() == fresh.scene.flattened());
}

#[test]
fn clipped_flow_paints_newly_exposed_rows_and_falls_back_for_overflow() {
    #[derive(Clone)]
    struct Clipped(bool);
    impl TreeView for Clipped {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().size(240., 180.).show(ui, |ui| {
                for i in 0..320 {
                    row()
                        .key(i)
                        .clip(i != 222 || self.0)
                        .size(160., 20.)
                        .background(if i < 100 { Color::Panel } else { Color::Accent })
                        .show(ui, |_| {});
                }
            });
        }
    }
    let mut ui = TreeTester::new(Clipped(true));
    ui.resize(240, 180);
    ui.frame();
    let first = ui.scene.flattened();
    assert!(first.commands.len() < 60, "count {}", first.commands.len());
    let event = line_or_pixel_wheel(3200., WheelDeltaMode::Pixel);
    assert!(ui.source.dispatch(&mut ui.text, event).handled);
    ui.frame();
    assert_eq!(vertical_offset(&ui), 3200.);
    let moved = ui.scene.flattened();
    assert!(moved.commands.len() < 60 && moved.commands.len() > 10);
    assert!(moved != first);
    ui.source.update(|v| v.0 = false);
    ui.frame();
    assert!(ui.scene.flattened().commands.len() > 320);
}

#[test]
fn nested_rows_replay_only_visible_ink_and_keep_hit_geometry() {
    #[derive(Default)]
    struct Rows {
        hovered: Option<usize>,
        declared: usize,
    }
    impl TreeView for Rows {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.hovered = None;
            self.declared = 0;
            scroll().size(240., 180.).show(ui, |ui| {
                column().width(200.).show(ui, |ui| {
                    column().width(200.).clip(true).show(ui, |ui| {
                        for i in 0..200 {
                            self.declared += 1;
                            let row = row()
                                .key(i)
                                .track_hover()
                                .size(200., 20.)
                                .shrink(0.)
                                .background(Color::Panel)
                                .show(ui, |ui| {
                                    box_()
                                        .size(10. + i as f32, 5.)
                                        .background(Color::Accent)
                                        .show(ui);
                                    if i == 150 {
                                        // Offscreen row with ink reaching into row 50.
                                        box_()
                                            .absolute(0., -2000.)
                                            .size(7., 7.)
                                            .background(Color::Accent)
                                            .show(ui);
                                    }
                                });
                            if row.hovered() {
                                self.hovered = Some(i);
                            }
                        }
                    });
                });
            });
        }
    }
    let mut ui = TreeTester::new(Rows::default());
    ui.resize(240, 180);
    ui.frame();
    assert_eq!(ui.view().declared, 200);
    crate::wheel(&mut ui, 0.25, WheelDeltaMode::Pixel);
    let fractional =
        plico_renderer::paint::prepared::PreparedCommands::expand_for_replay(&ui.scene, None, true);
    assert!(fractional.len() < 60, "{}", fractional.len());
    crate::wheel(&mut ui, -0.25, WheelDeltaMode::Pixel);
    for (delta, expected) in [(1000., 50), (400., 70), (-1400., 0)] {
        crate::wheel(&mut ui, delta, WheelDeltaMode::Pixel);
        assert_eq!(vertical_offset(&ui), expected as f32 * 20.);
        let flat = plico_renderer::paint::prepared::PreparedCommands::expand_for_replay(
            &ui.scene, None, true,
        );
        assert!(flat.len() < 60, "{}", flat.len());
        let has_fill = |width: f64| {
            flat.iter_from(0).any(|command| {
                let plico_renderer::PaintCommand::Fill {
                    shape, transform, ..
                } = command
                else {
                    return false;
                };
                let rect = transform.transform_rect_bbox(kurbo::Shape::bounding_box(shape));
                rect.width() == width && rect.y0 == 0.
            })
        };
        assert!(has_fill(10. + expected as f64));
        if expected == 50 {
            assert!(has_fill(7.));
        }
        ui.source.dispatch(
            &mut ui.text,
            UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Move,
                position: Point { x: 20., y: 10. },
                button: None,
                buttons: 0,
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }),
        );
        ui.source.update(|_| {});
        ui.frame();
        assert_eq!(ui.view().hovered, Some(expected));
        assert_eq!(ui.view().declared, 200);
    }
}

#[test]
fn fading_scrollbar_reuses_contents_until_a_child_timer_fires() {
    use plico_renderer::{PaintCommand, Scene};
    struct Loading;
    impl TreeView for Loading {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(240., 180.).show(ui, |ui| {
                    spinner_with(ui, "Working", 24., Color::Accent);
                    box_().height(400.).show(ui);
                });
            });
        }
    }

    fn body(scene: &Scene) -> Option<&Scene> {
        scene.commands.iter().find_map(|command| {
            let PaintCommand::Fragment { scene, .. } = command else {
                return None;
            };
            if scene
                .commands
                .iter()
                .any(|c| matches!(c, PaintCommand::PushClip { .. }))
            {
                scene.commands.iter().find_map(|c| match c {
                    PaintCommand::Fragment { scene, .. } => Some(scene),
                    _ => None,
                })
            } else {
                body(scene)
            }
        })
    }

    let mut ui = TreeTester::with_viewport(Loading, Size::new(300., 200.));
    ui.source.handle_event(UiEvent::Pointer(PointerEvent {
        phase: PointerPhase::Move,
        position: Point { x: 50., y: 50. },
        button: None,
        buttons: 0,
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    }));
    ui.frame();
    ui.advance(Duration::from_millis(800));
    let initial = body(&ui.scene).unwrap().clone();
    assert!(!initial.commands.is_empty());
    ui.advance(Duration::from_millis(8));
    assert!(initial.shares_commands_with(body(&ui.scene).unwrap()));
    // The spinner and scrollbar both expire at 825 ms, in either timer order.
    ui.advance(Duration::from_millis(17));
    let updated = body(&ui.scene).unwrap();
    assert!(!initial.shares_commands_with(updated));
    assert_ne!(initial.flattened(), updated.flattened());
}
