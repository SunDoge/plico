//! Run with scripts/wayland-input-smoke.sh.
#![cfg(target_os = "linux")]
use plico_renderer::{
    EventResponse, FrameSource, GestureEvent, GesturePhase, KeyPhase, Point, PointerButton,
    PointerEvent, PointerPhase, PointerType, UiEvent, WHEEL_LINE_DELTA, WheelDeltaMode, WheelEvent,
    WindowOptions,
};

#[derive(Default)]
struct Probe {
    contacts: Vec<PointerEvent>,
    gestures: Vec<GestureEvent>,
    wheel: Vec<WheelEvent>,
    history: Vec<(String, KeyPhase)>,
    mouse_buttons: Vec<(PointerButton, PointerPhase, u32)>,
    done: bool,
}

impl plico_window::Host for Probe {
    fn source(&mut self) -> &mut dyn FrameSource {
        self
    }
    fn exiting(&self) -> bool {
        self.done
    }
}
impl FrameSource for Probe {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::BLACK
    }
    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        match event {
            UiEvent::Pointer(e) if e.properties.pointer_type == PointerType::Touch => {
                self.contacts.push(e)
            }
            UiEvent::Pointer(e) if let Some(button) = e.button => {
                self.mouse_buttons.push((button, e.phase, e.buttons))
            }
            UiEvent::Gesture(e) => self.gestures.push(e),
            UiEvent::Wheel(e) => self.wheel.push(e),
            UiEvent::Key(e) if e.key == "Escape" => self.done = true,
            UiEvent::Key(e) if matches!(e.key.as_str(), "BrowserBack" | "BrowserForward") => {
                assert!(!e.repeat && !e.synthetic);
                assert!(e.code.is_empty());
                self.history.push((e.key, e.phase));
            }
            _ => {}
        }
        EventResponse::default()
    }
}

#[test]
#[ignore = "requires isolated Fakeland with touch enabled"]
fn contact_identity_and_gesture_coordinates() {
    use GestureEvent::*;
    use GesturePhase::*;
    use PointerPhase::*;
    let mut probe = Probe::default();
    plico_window_wayland::run_host(
        WindowOptions::new()
            .decorations(false)
            .title("InputProbe")
            .initial_inner_size(560, 380),
        &mut probe,
    )
    .unwrap();
    let events = &probe.contacts;
    assert_eq!(
        events.iter().map(|p| p.phase).collect::<Vec<_>>(),
        [Down, Down, Move, Up, Up, Down, Up]
    );
    assert_eq!(
        events
            .iter()
            .map(|p| p.properties.primary)
            .collect::<Vec<_>>(),
        [true, false, false, true, false, true, true]
    );
    assert_ne!(events[0].properties.id, events[1].properties.id);
    assert_eq!(events[0].properties.id, events[3].properties.id);
    assert_eq!(events[1].properties.id, events[4].properties.id);
    assert_eq!(events[0].position, Point { x: 41.5, y: 76.25 });
    assert_eq!(events[4].position, Point { x: 120.5, y: 82.25 });
    let focal = Some(Point { x: 89.5, y: 72.25 });
    let pan = |phase, delta_x, delta_y| Pan {
        position: focal,
        phase,
        delta_x,
        delta_y,
    };
    let pinch = |phase, delta| Pinch {
        phase,
        delta,
        position: focal,
    };
    let rotation = |phase, delta| Rotation {
        phase,
        delta,
        position: focal,
    };
    let hold = |phase, fingers| Hold {
        position: focal,
        phase,
        fingers: Some(fingers),
    };
    assert_eq!(
        probe.gestures,
        [
            pan(Started, 0., 0.),
            pinch(Started, 0.),
            rotation(Started, 0.),
            pan(Changed, 3.25, -2.),
            pinch(Changed, 0.5),
            rotation(Changed, -30.),
            pan(Changed, 0., 0.),
            pinch(Changed, 0.25),
            rotation(Changed, 10.),
            pan(Ended, 0., 0.),
            pinch(Ended, 0.),
            rotation(Ended, 0.),
            pan(Started, 0., 0.),
            pan(Changed, 10.5, -5.),
            pan(Cancelled, 0., 0.),
            hold(Started, 2),
            hold(Ended, 2),
            hold(Started, 3),
            hold(Cancelled, 3),
        ]
    );
    let wheel: Vec<_> = probe
        .wheel
        .iter()
        .map(|event| (event.delta_mode, event.delta_y, event.phase))
        .collect();
    assert_eq!(
        wheel,
        [
            (WheelDeltaMode::Line, WHEEL_LINE_DELTA / 2., Changed),
            (WheelDeltaMode::Line, WHEEL_LINE_DELTA, Changed),
            (WheelDeltaMode::Pixel, 9., Started),
        ],
    );
    assert_eq!(
        probe
            .history
            .iter()
            .map(|(key, phase)| (key.as_str(), *phase))
            .collect::<Vec<_>>(),
        [
            ("BrowserBack", KeyPhase::Down),
            ("BrowserBack", KeyPhase::Up),
            ("BrowserForward", KeyPhase::Down),
            ("BrowserForward", KeyPhase::Up),
            ("BrowserBack", KeyPhase::Down),
            ("BrowserBack", KeyPhase::Up),
            ("BrowserForward", KeyPhase::Down),
            ("BrowserForward", KeyPhase::Up),
        ],
    );
    assert_eq!(
        probe.mouse_buttons,
        [
            (PointerButton::Other(7), Down, 1 << 7),
            (PointerButton::Other(7), Up, 0)
        ]
    );
}

#[test]
#[ignore = "requires KWin on an isolated Wayland session"]
fn resize_outside_content() {
    #[derive(Default)]
    struct Window {
        clicks: Vec<Point>,
        dimensions: (u32, u32),
        done: bool,
    }
    impl plico_window::Host for Window {
        fn source(&mut self) -> &mut dyn FrameSource {
            self
        }
        fn exiting(&self) -> bool {
            self.done
        }
    }
    impl FrameSource for Window {
        fn base_color(&self) -> peniko::Color {
            peniko::Color::BLACK
        }
        fn handle_event(&mut self, event: UiEvent) -> EventResponse {
            match event {
                UiEvent::Pointer(p) if p.phase == PointerPhase::Down => {
                    self.clicks.push(p.position)
                }
                UiEvent::WindowMetrics(m) => self.dimensions = (m.logical_width, m.logical_height),
                UiEvent::Key(k) if k.key == "Escape" => self.done = true,
                _ => {}
            }
            EventResponse::default()
        }
    }
    let mut window = Window::default();
    plico_window_wayland::run_host(
        WindowOptions::new()
            .title("ResizeProbe")
            .app_id("dev.plico.ResizeProbe")
            .icon(plico_renderer::WindowIcon::Rgba {
                size: 16,
                pixels: [0x80, 0x40, 0xf0, 0x80].repeat(16 * 16),
            })
            .decorations(false)
            .linux_csd(false)
            .resize_edges(plico_renderer::WindowResizeEdges::RIGHT)
            .initial_inner_size(560, 380),
        &mut window,
    )
    .unwrap();
    assert_eq!(window.clicks, [Point { x: 559., y: 100. }]);
    assert!(window.dimensions.0 > 580, "size: {:?}", window.dimensions);
    assert_eq!(window.dimensions.1, 380);
}

#[test]
#[ignore = "requires an isolated compositor supporting relative pointer and pointer constraints"]
fn pointer_lock_and_confine() {
    use plico::PointerConstraint;
    #[derive(Default)]
    struct View {
        mode: PointerConstraint,
        motion: Vec<plico::RelativeMotion>,
        done: bool,
    }
    impl plico_tree::TreeView for View {
        fn show(&mut self, _: &mut plico_tree::Ui<'_>) {}
        fn pointer_constraint(&self) -> PointerConstraint {
            self.mode
        }
        fn on_relative_motion(&mut self, motion: plico::RelativeMotion) -> bool {
            self.motion.push(motion);
            true
        }
        fn on_unhandled_key(
            &mut self,
            key: &plico_renderer::KeyEvent,
            _: std::time::Duration,
        ) -> bool {
            match key.key.as_str() {
                "F1" => self.mode = PointerConstraint::Confined,
                "F2" => self.mode = PointerConstraint::Locked,
                "F3" => self.mode = PointerConstraint::Free,
                "Escape" => self.done = true,
                _ => return false,
            }
            true
        }
    }
    struct Window(plico_tree::TreeSource<View>);
    impl plico_window::Host for Window {
        fn source(&mut self) -> &mut dyn FrameSource {
            &mut self.0
        }
        fn exiting(&self) -> bool {
            self.0.view().done
        }
    }
    let mut window = Window(plico_tree::TreeSource::new(View::default()));
    plico_window_wayland::run_host(
        WindowOptions::new().decorations(false).title("LockProbe"),
        &mut window,
    )
    .unwrap();
    let v = window.0.view();
    assert_eq!(v.mode, PointerConstraint::Free);
    assert_eq!(v.motion.len(), 1, "{:?}", v.motion);
    assert_eq!(v.motion[0].delta, (14., -8.));
    assert_eq!(v.motion[0].unaccelerated, (14., -8.));
}
