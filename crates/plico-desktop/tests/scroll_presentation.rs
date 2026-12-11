#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;

use std::time::Duration;

use plico::VirtualClock;
use plico_renderer::{
    FrameSource, Modifiers, PaintCommand, Point, PointerButton, PointerEvent, PointerPhase, Scene,
    SemanticRole, TextContext, UiEvent, WheelDeltaMode,
};
use plico_tree::{TreeSource, prelude::*, widgets::ScrollWidget};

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
                    virtual_list(ui, 10_000, 24., 240., None, |ui, index| {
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

struct Harness {
    source: TreeSource<Demo>,
    clock: VirtualClock,
    text: TextContext,
    scene: Scene,
}

impl Harness {
    fn new(observe: bool, virtualized: bool) -> Self {
        Self::with_demo(Demo {
            observe,
            virtualized,
            ..Demo::default()
        })
    }

    fn with_demo(demo: Demo) -> Self {
        let clock = VirtualClock::default();
        let mut source = TreeSource::with_clock(demo, clock.clone());
        source.set_semantics_enabled(true);
        let mut test = Self {
            source,
            clock,
            text: TextContext::new(),
            scene: Scene::new(),
        };
        test.frame();
        test
    }

    fn frame(&mut self) {
        self.source
            .render_frame(&mut self.scene, &mut self.text, (600, 400), 1.)
            .unwrap();
    }

    fn advance(&mut self, millis: u64) {
        self.clock.advance(Duration::from_millis(millis)).unwrap();
        self.frame();
    }

    fn wheel(&mut self, delta: f64) {
        let wheel =
            wheel_events::scroll(Point { x: 20., y: 20. }, [0., delta], WheelDeltaMode::Line);
        assert!(self.source.handle_event(wheel).handled);
    }

    fn offset(&self) -> f32 {
        let id = self
            .source
            .tree
            .find_widget::<ScrollWidget>(|_| true)
            .unwrap();
        self.source
            .tree
            .mounted_widget(id)
            .unwrap()
            .as_any()
            .downcast_ref::<ScrollWidget>()
            .unwrap()
            .offset()
    }

    fn position_of(&mut self, label: &str) -> Point {
        let semantics = self.source.semantics();
        let rect = semantics
            .node_by_role(SemanticRole::Button, label, None)
            .unwrap()
            .bounds;
        let position = Point {
            x: f64::from((rect[0] + rect[2]) / 2.),
            y: f64::from((rect[1] + rect[3]) / 2.),
        };
        assert!((0.0..240.0).contains(&position.y), "target must be visible");
        position
    }

    fn pointer(&mut self, phase: PointerPhase, position: Point) -> plico_renderer::EventResponse {
        self.source.prepare_for_event(&mut self.text).unwrap();
        self.source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }))
    }

    fn click_row_20(&mut self) {
        let at = self.position_of("Row 20");
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            assert!(self.pointer(phase, at).handled);
        }
        self.frame();
    }

    fn bar_alpha(&self) -> Option<f32> {
        let scene = self.scene.project_scroll_paint().unwrap();
        let marker = scene.scroll_paint().unwrap();
        match &scene.commands[marker.overlay..marker.horizontal_overlay] {
            [] => None,
            [
                PaintCommand::Fill {
                    brush: peniko::Brush::Solid(color),
                    ..
                },
            ] => Some(color.components[3]),
            _ => panic!("expected one vertical scrollbar"),
        }
    }

    fn reduce_motion(&mut self) {
        self.source
            .tree
            .set_display_preferences(plico::DisplayPreferences {
                reduce_motion: true,
                ..Default::default()
            });
    }
}

#[test]
fn ordinary_scroll_moves_geometry_without_redeclaring_or_relayout() {
    let mut test = Harness::new(false, false);
    let calls = test.source.view().calls;
    test.wheel(480.);
    for _ in 0..10 {
        test.advance(16);
        assert_eq!(test.source.view().calls, calls);
        assert_eq!(test.source.tree.last_layout_runs(), 0);
    }
    assert_eq!(test.offset(), 480.);
    assert!(!test.source.has_anim());
    assert!(test.source.animation_deadline().is_some());
    test.advance(1001);
    assert_eq!(test.source.view().calls, calls);
    assert!(!test.source.has_anim());
    test.frame();
    assert_eq!(test.source.tree.last_paint_runs(), 0);
    test.click_row_20();
    assert_eq!(test.source.view().clicks, 1);
    assert_eq!(test.source.view().last_clicked, Some(20));
}

#[test]
fn repeated_wheel_events_only_redeclare_when_scroll_is_observed() {
    for direct in [false, true] {
        for observe in [false, true] {
            let mut test = Harness::new(observe, false);
            if direct {
                test.reduce_motion();
                test.frame();
            }
            let initial_calls = test.source.view().calls;
            for _ in 0..8 {
                test.clock.advance(Duration::from_millis(16)).unwrap();
                test.source.prepare_for_event(&mut test.text).unwrap();
                let calls = test.source.view().calls;
                test.wheel(48.);
                test.frame();
                assert_eq!(
                    test.source.view().calls - calls,
                    usize::from(observe && direct)
                );
                assert_eq!(test.source.tree.last_layout_runs(), 0);
            }
            if !observe {
                assert_eq!(test.source.view().calls, initial_calls);
            }
            test.advance(200);
            assert_eq!(test.offset(), 384.);
            if observe {
                assert_eq!(test.source.view().feedback, Some((384., 23_760.)));
            }
            test.advance(1001);
            assert!(!test.source.has_anim());
            test.frame();
            assert_eq!(test.source.tree.last_paint_runs(), 0);
        }
    }
}

#[test]
fn smooth_virtual_wheel_retarget_does_not_declare_twice_at_the_same_position() {
    let mut test = Harness::new(false, true);
    test.wheel(480.);
    test.clock.advance(Duration::from_millis(80)).unwrap();
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.source.view().first, 14);
    let calls = test.source.view().calls;
    test.wheel(48.);
    test.frame();
    assert_eq!(test.source.view().calls, calls);
    assert_eq!(test.source.view().first, 14);
    test.advance(160);
    assert_eq!(test.source.view().calls, calls + 1);
    assert_eq!(test.offset(), 528.);
    assert_eq!(test.source.view().first, 19);
}

#[test]
fn direct_scroll_prepares_click_geometry_and_preserves_external_updates() {
    let mut test = Harness::new(false, false);
    test.reduce_motion();
    test.frame();
    let calls = test.source.view().calls;
    test.wheel(480.);
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.source.view().calls, calls);
    assert_eq!(test.offset(), 480.);
    test.click_row_20();
    assert_eq!(test.source.view().clicks, 1);
    assert_eq!(test.source.view().last_clicked, Some(20));
    test.source.update(|view| view.clicks += 10);
    test.wheel(48.);
    let calls = test.source.view().calls;
    test.frame();
    assert!(test.source.view().calls > calls);
    assert_eq!(test.source.view().clicks, 11);
}

#[test]
fn direct_virtual_scroll_mounts_rows_before_the_next_event() {
    let mut test = Harness::new(false, true);
    test.reduce_motion();
    test.frame();
    let calls = test.source.view().calls;
    test.wheel(480.);
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.source.view().calls, calls + 1);
    assert_eq!(test.source.view().first, 17);
    assert_eq!(test.offset(), 480.);
    assert!(test.source.semantics().nodes.len() < 50);
    test.frame();
    assert_eq!(test.source.view().calls, calls + 1);
}

#[test]
fn reading_scroll_geometry_invalidates_and_stops_when_no_longer_read() {
    let mut test = Harness::new(true, false);
    let calls = test.source.view().calls;
    test.wheel(480.);
    test.advance(80);
    assert_eq!(test.source.view().calls, calls + 1);
    assert_eq!(test.source.view().feedback, Some((420., 23_760.)));
    test.source.update(|view| view.observe = false);
    test.frame();
    let calls = test.source.view().calls;
    test.advance(80);
    assert_eq!(test.source.view().calls, calls);
    assert_eq!(test.offset(), 480.);
    assert_eq!(test.source.view().feedback, None);
}

#[test]
fn virtual_rows_are_declared_at_each_presented_position() {
    let mut test = Harness::new(false, true);
    let calls = test.source.view().calls;
    test.wheel(480.);
    test.advance(80);
    assert_eq!(test.source.view().calls, calls + 1);
    assert_eq!(test.source.view().first, 14);
    assert!(test.source.semantics().nodes.len() < 50);
    test.advance(80);
    assert_eq!(test.source.view().first, 17);
    assert_eq!(test.offset(), 480.);
}

#[test]
fn final_scroll_position_is_presented_even_when_an_event_hits_nothing() {
    let mut test = Harness::new(false, false);
    let calls = test.source.view().calls;
    test.wheel(480.);
    test.clock.advance(Duration::from_millis(160)).unwrap();
    test.source.prepare_for_event(&mut test.text).unwrap();
    assert_eq!(test.source.view().calls, calls);
    assert_eq!(test.offset(), 480.);
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    assert!(!test.source.has_anim());
    let response = test.pointer(PointerPhase::Move, Point { x: 550., y: 350. });
    assert!(!response.handled);
    assert!(response.request_redraw);
    test.frame();
    let projected = test.scene.project_scroll_paint().unwrap();
    assert_eq!(projected.scroll_paint().unwrap().offset, [0., -480.]);
    assert!(test.source.animation_deadline().is_some());
    assert!(test.source.tree.last_paint_runs() > 0);
    assert_eq!(test.source.view().calls, calls);
}

#[test]
fn scrollbar_holds_without_frames_then_fades_without_layout_or_declaration() {
    let mut test = Harness::with_demo(Demo {
        passive: true,
        ..Demo::default()
    });
    let calls = test.source.view().calls;
    assert_eq!(test.bar_alpha(), None);
    assert_eq!(test.source.animation_deadline(), None);
    assert!(
        test.pointer(PointerPhase::Move, Point { x: 50., y: 50. })
            .request_redraw
    );
    test.frame();
    assert_eq!(test.bar_alpha(), Some(0.5));
    assert!(!test.source.has_anim());
    assert!(test.source.animation_deadline().is_some());
    test.advance(799);
    assert!(!test.source.has_anim());
    assert_eq!(test.bar_alpha(), Some(0.5));
    test.advance(1);
    assert!(test.source.has_anim());
    test.advance(100);
    assert_eq!(test.bar_alpha(), Some(0.25));
    assert_eq!(test.source.tree.last_layout_runs(), 0);
    assert_eq!(test.source.view().calls, calls);
    test.advance(100);
    assert_eq!(test.bar_alpha(), None);
    assert_eq!(test.source.animation_deadline(), None);
    assert!(!test.source.has_anim());
    test.wheel(100.);
    test.advance(160);
    assert!(test.source.animation_deadline().is_some());
    test.source.update(|view| view.omit_port = true);
    test.frame();
    assert_eq!(test.source.animation_deadline(), None);
    assert!(!test.source.has_anim());
}

#[test]
fn hidden_bar_passes_presses_through_and_visible_track_pins_before_fading() {
    let mut test = Harness::new(false, false);
    let edge = Point { x: 294., y: 12. };
    assert_eq!(test.bar_alpha(), None);
    assert!(test.pointer(PointerPhase::Down, edge).handled);
    assert!(test.pointer(PointerPhase::Up, edge).handled);
    test.frame();
    assert_eq!(test.source.view().clicks, 1);
    assert_eq!(test.bar_alpha(), Some(0.5));

    test.pointer(PointerPhase::Down, edge);
    test.frame();
    test.pointer(PointerPhase::Move, Point { x: 550., ..edge });
    test.frame();
    test.advance(1_200);
    assert_eq!(test.bar_alpha(), Some(0.5));
    assert_eq!(test.source.animation_deadline(), None);
    test.pointer(PointerPhase::Up, edge);
    test.pointer(PointerPhase::Leave, Point { x: 550., y: 350. });
    test.frame();
    test.advance(1_000);
    assert_eq!(test.source.view().clicks, 1);
    assert_eq!(test.bar_alpha(), None);
    assert!(!test.source.has_anim());

    test.reduce_motion();
    test.frame();
    test.pointer(PointerPhase::Move, Point { x: 50., y: 50. });
    test.frame();
    assert_eq!(test.bar_alpha(), Some(0.5));
    test.advance(800);
    assert_eq!(test.bar_alpha(), None);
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
