#[cfg(feature = "clipboard")]
mod clipboard;
#[cfg(all(target_os = "linux", feature = "x11"))]
mod gpu_recovery;
mod services;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use super::event_translate::{
    FrameWake, allowed_external_url, content_pointer_position, frame_wake, namespaced_pointer_id,
    physical_key_name, pointer_source_properties, printable_key_text, resize_direction_at,
    scheduled_frame_wake, unconsumed_key_text, update_present_retry, window_capabilities,
};
use super::*;
use peniko::Color;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use plico_renderer::PointerType;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use plico_renderer::source::KeyLocation;
#[cfg(all(target_os = "linux", feature = "x11"))]
use plico_renderer::text::TextContext;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Waker;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::event::PointerSource;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::keyboard::{Key, NamedKey};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::raw_window_handle::WaylandWindowHandle;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::window::{ImeHint, ImePurpose as WinitImePurpose};
struct EventActionSource {
    effects: crate::EffectQueue,
    drained: Arc<AtomicUsize>,
}

struct EventRecordingSource(Arc<Mutex<Vec<UiEvent>>>);

struct EffectRecordingSource(Arc<Mutex<Vec<crate::EffectCompletion>>>);

struct BackgroundExitSource {
    pending: bool,
}

impl FrameSource for BackgroundExitSource {
    fn base_color(&self) -> Color {
        Color::BLACK
    }

    fn poll_async(&mut self) -> bool {
        self.pending
    }

    fn take_effect(&mut self) -> Option<crate::EffectRequest> {
        self.pending.then(|| {
            self.pending = false;
            crate::EffectRequest {
                id: crate::EffectId(9),
                scope: crate::EffectScope::Window(crate::initial_window_resource_key(0)),
                payload: crate::EffectPayload::ApplicationExit,
            }
        })
    }
}

#[test]
fn background_wake_drains_exit_effect_without_a_native_surface() {
    let mut app = App::new(Box::new(BackgroundExitSource { pending: true }));

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    assert!(app.state.is_none());
    assert!(app.poll_background_work());
    assert!(app.application_exit_requested);
}

impl FrameSource for EffectRecordingSource {
    fn base_color(&self) -> Color {
        Color::BLACK
    }

    fn complete_effect(&mut self, completion: crate::EffectCompletion) {
        self.0.lock().unwrap().push(completion);
    }
}

#[test]
fn modal_effects_complete_after_waking_without_blocking_dispatch() {
    let completions = Arc::new(Mutex::new(Vec::new()));
    let wake_count = Arc::new(AtomicUsize::new(0));
    let pending_waker = Arc::new(Mutex::new(None::<Waker>));
    let ready = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut app = App::new(Box::new(EffectRecordingSource(completions.clone())));
    let wake_count_for_callback = wake_count.clone();
    app.set_wake_callback(Arc::new(move || {
        wake_count_for_callback.fetch_add(1, Ordering::Relaxed);
    }));

    let pending_waker_for_future = pending_waker.clone();
    let ready_for_future = ready.clone();
    app.pending_modal_effects
        .push(Box::pin(std::future::poll_fn(move |context| {
            if ready_for_future.load(Ordering::Relaxed) {
                Poll::Ready(crate::EffectCompletion {
                    id: crate::EffectId(7),
                    op: crate::effect::builtin::DIALOG_MESSAGE,
                    result: crate::EffectResult::DialogMessage("ok".into()),
                })
            } else {
                *pending_waker_for_future.lock().unwrap() = Some(context.waker().clone());
                Poll::Pending
            }
        })));

    assert!(!app.poll_modal_effects());
    assert!(completions.lock().unwrap().is_empty());

    let wakes_before_ready = wake_count.load(Ordering::Relaxed);
    ready.store(true, Ordering::Relaxed);
    pending_waker.lock().unwrap().take().unwrap().wake();
    assert!(wake_count.load(Ordering::Relaxed) > wakes_before_ready);
    assert!(app.poll_modal_effects());
    assert_eq!(completions.lock().unwrap().len(), 1);
    assert!(!app.poll_modal_effects());
}

#[test]
fn worker_effect_completions_are_drained_on_the_event_loop_thread() {
    let completions = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EffectRecordingSource(completions.clone())));
    assert!(!app.poll_effect_completions());
    assert!(app.effect_completions.get().is_none());
    app.effect_sender()
        .send(crate::EffectCompletion {
            id: crate::EffectId(8),
            op: crate::effect::builtin::NOTIFICATION_SHOW,
            result: crate::EffectResult::Unit,
        })
        .unwrap();

    assert!(app.poll_effect_completions());
    assert_eq!(completions.lock().unwrap().len(), 1);
    assert!(!app.poll_effect_completions());
}

impl FrameSource for EventRecordingSource {
    fn base_color(&self) -> Color {
        Color::BLACK
    }

    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        self.0.lock().unwrap().push(event);
        EventResponse::handled()
    }
}

#[test]
fn targeted_window_commands_do_not_affect_other_windows() {
    let source =
        || Box::new(EventRecordingSource(Arc::new(Mutex::new(Vec::new())))) as Box<dyn FrameSource>;
    let mut windows = [App::new(source()), App::new(source())];
    windows[0].window_key = WindowResourceKey::from_parts(11, 1).unwrap();
    windows[1].window_key = WindowResourceKey::from_parts(22, 1).unwrap();

    let target_key = windows[1].window_key;
    let target = find_window_by_key(windows.iter_mut(), target_key).expect("target window");
    apply_window_command(target, WindowCommand::Close);

    assert!(!windows[0].close_requested);
    assert!(windows[1].close_requested);
    assert!(
        find_window_by_key(
            windows.iter_mut(),
            WindowResourceKey::from_parts(99, 1).unwrap()
        )
        .is_none()
    );
}

#[test]
fn decoration_commands_update_the_window_contract_before_surface_creation() {
    let source = Box::new(EventRecordingSource(Arc::new(Mutex::new(Vec::new()))));
    let mut app = App::with_options(
        source,
        WindowOptions::new().decorations(true).corner_radius(16),
    );

    apply_window_command(&mut app, WindowCommand::SetDecorations(false));

    assert!(!app.window_options.decorations);
    assert_eq!(app.window_options.corner_radius, 16);
}

#[test]
fn stacking_level_updates_before_native_surface_creation() {
    use plico_renderer::source::WindowLevel;

    let source = Box::new(EventRecordingSource(Arc::new(Mutex::new(Vec::new()))));
    let mut app = App::with_options(source, WindowOptions::new());
    for level in [
        WindowLevel::AlwaysOnTop,
        WindowLevel::AlwaysOnBottom,
        WindowLevel::Normal,
    ] {
        apply_window_command(&mut app, WindowCommand::SetWindowLevel(level));
        assert_eq!(app.window_options.window_level, level);
    }
}

#[test]
fn closed_window_handles_cannot_target_reused_slots() {
    let mut resources = SlotMap::<WindowSlotKey, ()>::with_key();
    let closed = resources.insert(());
    let closed_id = closed.data().as_ffi();

    assert_eq!(resources.remove(closed), Some(()));

    let replacement = resources.insert(());
    let replacement_id = replacement.data().as_ffi();

    assert_eq!(closed_id as u32, replacement_id as u32);
    assert_ne!(closed_id, replacement_id);
    assert!(!resources.contains_key(WindowSlotKey::from(KeyData::from_ffi(closed_id))));
    assert!(resources.contains_key(WindowSlotKey::from(KeyData::from_ffi(replacement_id))));
}

#[test]
fn external_url_actions_allow_only_web_and_mail_schemes() {
    assert_eq!(
        allowed_external_url("https://example.com/path")
            .as_ref()
            .map(url::Url::scheme),
        Some("https")
    );
    assert_eq!(
        allowed_external_url("http://example.com")
            .as_ref()
            .map(url::Url::scheme),
        Some("http")
    );
    assert_eq!(
        allowed_external_url("mailto:user@example.com?subject=Hello")
            .as_ref()
            .map(url::Url::scheme),
        Some("mailto")
    );
    for unsafe_url in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "mailto:user@example.com\n",
        r"https://example.com\bad",
        "not a url",
    ] {
        assert_eq!(allowed_external_url(unsafe_url), None, "{unsafe_url}");
    }
}

impl FrameSource for EventActionSource {
    fn base_color(&self) -> Color {
        Color::BLACK
    }

    fn handle_event(&mut self, _event: UiEvent) -> EventResponse {
        self.effects
            .push(crate::EffectPayload::window(WindowCommand::SetTitle(
                "event effect".into(),
            )));
        EventResponse::handled()
    }

    fn take_effect(&mut self) -> Option<crate::EffectRequest> {
        let request = self.effects.pop()?;
        self.drained.fetch_add(1, Ordering::Relaxed);
        Some(request)
    }
}

#[test]
fn dispatch_event_drains_synchronous_effects() {
    let drained = Arc::new(AtomicUsize::new(0));
    let mut app = App::new(Box::new(EventActionSource {
        effects: crate::EffectQueue::default(),
        drained: drained.clone(),
    }));

    assert!(app.dispatch_event(UiEvent::Focus(true)).handled);
    assert_eq!(drained.load(Ordering::Relaxed), 1);
}

#[test]
fn focus_loss_cancels_pressed_pointers_and_resets_physical_modifiers() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    app.pointer_position = Point { x: 12.0, y: 34.0 };
    app.pointer_buttons = 5;
    app.pointer_states.insert(
        PointerProperties::default().id,
        (
            app.pointer_position,
            app.pointer_buttons,
            PointerProperties::default(),
        ),
    );
    app.modifiers = Modifiers::CONTROL | Modifiers::SHIFT;

    app.dispatch_focus_change(false);

    assert_eq!(app.pointer_buttons, 0);
    assert_eq!(app.modifiers, Modifiers::default());
    assert_eq!(
        *events.lock().unwrap(),
        [
            UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Cancel,
                position: Point { x: 12.0, y: 34.0 },
                button: None,
                buttons: 0,
                modifiers: Modifiers::CONTROL | Modifiers::SHIFT,
                properties: PointerProperties::default(),
            }),
            UiEvent::ModifiersChanged(Modifiers::default()),
            UiEvent::Focus(false),
        ]
    );
}

#[cfg(all(
    any(target_os = "linux", target_os = "windows", target_os = "macos"),
    feature = "wgpu"
))]
#[test]
fn native_surface_teardown_clears_composition_and_delivers_cancellation_once() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    let point = Point { x: 12., y: 34. };
    let primary = PointerProperties::default();
    let other = PointerProperties {
        id: plico_renderer::PointerId { lo: 2, hi: 0 },
        ..primary
    };
    app.modifiers = Modifiers::SHIFT;

    app.update_pointer_state(point, 1, primary);
    app.update_pointer_state(point, 1, other);

    let pointer_cancel = |properties| {
        UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Cancel,
            position: point,
            button: None,
            buttons: 0,
            modifiers: Modifiers::SHIFT,
            properties,
        })
    };
    let mut teardown = plico_window::WindowEvents::default();
    teardown.push(UiEvent::Ime(ImeEvent::Disabled));
    teardown.push(UiEvent::ModifiersChanged(Modifiers::empty()));
    teardown.push(UiEvent::Focus(false));
    teardown.push(pointer_cancel(primary));
    app.dispatch_native_teardown(teardown);

    assert_eq!(app.pointer_buttons, 0);
    assert!(app.modifiers.is_empty());
    assert_eq!(
        *events.lock().unwrap(),
        [
            UiEvent::Ime(ImeEvent::Disabled),
            pointer_cancel(primary),
            pointer_cancel(other),
            UiEvent::ModifiersChanged(Modifiers::empty()),
            UiEvent::Focus(false),
        ]
    );
}

#[cfg(all(
    any(target_os = "linux", target_os = "windows", target_os = "macos"),
    feature = "wgpu"
))]
#[test]
fn window_drag_uses_one_live_press_and_keeps_its_origin() {
    use plico_window::Host;
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    let props = PointerProperties::default();
    let button = |app: &mut App, buttons| {
        app.dispatch(UiEvent::Pointer(PointerEvent {
            phase: if buttons == 0 {
                PointerPhase::Up
            } else {
                PointerPhase::Down
            },
            button: Some(PointerButton::Primary),
            buttons,
            position: Point { x: 0., y: 0. },
            modifiers: Default::default(),
            properties: props,
        }));
    };
    assert!(!app.arm_window_drag());
    button(&mut app, 1);
    assert!(app.arm_window_drag());
    let near = Point { x: 6., y: 0. };
    let far = Point { x: 9., y: 0. };
    app.update_pointer_state(near, 1, props);
    assert!(app.arm_window_drag());
    assert!(!app.take_window_drag(props.id, near));
    assert!(app.take_window_drag(props.id, far));
    app.hand_off_window_drag(far, props);
    assert!(!app.arm_window_drag());
    assert!(!app.take_window_drag(props.id, far));
    assert_eq!(app.pointer_buttons, 0);
    assert!(matches!(
        events.lock().unwrap().last(),
        Some(UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Cancel,
            ..
        }))
    ));
    button(&mut app, 1);
    assert!(app.arm_window_drag());
    button(&mut app, 0);
    assert!(!app.arm_window_drag());
    assert!(!app.take_window_drag(props.id, far));
}

#[cfg(all(
    any(target_os = "linux", target_os = "windows", target_os = "macos"),
    feature = "wgpu"
))]
#[test]
fn native_window_drag_ignores_secondary_release() {
    use plico_window::Host;
    let mut app = App::new(Box::new(EventRecordingSource(Default::default())));
    let pointer = |phase, button, buttons, x| {
        UiEvent::mouse(
            phase,
            Point { x, y: 0. },
            button,
            buttons,
            Default::default(),
        )
    };
    let primary = PointerButton::Primary.mask();
    app.dispatch(pointer(
        PointerPhase::Down,
        Some(PointerButton::Primary),
        primary,
        0.,
    ));
    assert!(app.arm_window_drag());
    app.dispatch(pointer(
        PointerPhase::Up,
        Some(PointerButton::Secondary),
        primary,
        2.,
    ));
    let mut used = None;
    let result = app.dispatch_with_window_move(
        pointer(PointerPhase::Move, None, primary, 9.),
        &mut |pointer| {
            used = Some(pointer.id);
            true
        },
    );
    assert!(result.handled);
    assert_eq!(used, Some(PointerProperties::default().id));
    assert!(app.pending_window_commands.is_empty());
}

#[cfg(all(
    any(target_os = "linux", target_os = "windows", target_os = "macos"),
    feature = "wgpu"
))]
#[test]
fn native_window_drag_keeps_pointer_input_if_the_driver_refuses() {
    use plico_window::Host;
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    let props = PointerProperties::default();
    let buttons = PointerButton::Primary.mask();
    app.update_pointer_state(Point { x: 0., y: 0. }, buttons, props);
    assert!(app.arm_window_drag());
    let event = PointerEvent {
        phase: PointerPhase::Move,
        position: Point { x: 10., y: 0. },
        button: None,
        buttons,
        modifiers: Default::default(),
        properties: props,
    };
    app.dispatch_with_window_move(UiEvent::Pointer(event), &mut |_| false);
    assert!(matches!(
        events.lock().unwrap().as_slice(),
        [UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Move,
            ..
        })]
    ));
    assert_eq!(app.pointer_buttons, buttons);
    assert!(app.pending_window_commands.is_empty());
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod winit_tests;
#[cfg(target_os = "linux")]
#[cfg(feature = "x11")]
mod x11;

#[cfg(all(any(target_os = "windows", target_os = "linux"), feature = "wgpu"))]
#[test]
fn titlebar_double_click_only_toggles_for_two_armed_clicks() {
    use plico_window::Host;
    let mut app = App::new(Box::new(EventRecordingSource(Arc::new(Mutex::new(
        Vec::new(),
    )))));
    let click = |app: &mut App, x, title: bool| {
        let point = Point { x, y: 8. };
        app.dispatch(UiEvent::mouse_drag(
            PointerPhase::Down,
            point,
            Modifiers::empty(),
        ));
        if title {
            assert!(app.arm_window_drag());
        }
        app.dispatch(UiEvent::mouse_drag(
            PointerPhase::Up,
            point,
            Modifiers::empty(),
        ));
    };
    click(&mut app, 12., true);
    click(&mut app, 120., true);
    click(&mut app, 120., false);
    click(&mut app, 120., true);
    assert!(app.pending_window_commands.is_empty());
    click(&mut app, 120., true);
    assert_eq!(
        app.pending_window_commands,
        [(app.window_key, WindowCommand::ToggleMaximized)]
    );
    app.window_metrics.fullscreen = true;
    click(&mut app, 120., true);
    click(&mut app, 120., true);
    assert_eq!(app.pending_window_commands.len(), 1);
}

#[cfg(all(target_os = "windows", feature = "wgpu"))]
#[test]
#[ignore = "requires a Windows desktop"]
fn titlebar_press_effect_can_arrive_during_release_preparation() {
    use plico_window::{Driver, Host};
    let mut driver = plico_window_win32::Win32Loop::connect().unwrap();
    let mut app = App::with_options(
        Box::new(EventRecordingSource(Arc::new(Mutex::new(Vec::new())))),
        WindowOptions::new().decorations(false),
    );
    driver
        .open(app.window_key, app.window_options.clone())
        .unwrap();
    app.native_host = Some(native::Services::attach(&driver, &mut app));
    let point = Point { x: 100., y: 10. };
    for _ in 0..2 {
        app.dispatch(UiEvent::mouse_drag(
            PointerPhase::Down,
            point,
            Modifiers::empty(),
        ));
        let mut effects = crate::EffectQueue::default();
        effects.push(crate::EffectPayload::window(WindowCommand::StartDragging));
        app.source = Box::new(EventActionSource {
            effects,
            drained: Default::default(),
        });
        app.dispatch(UiEvent::mouse_drag(
            PointerPhase::Up,
            point,
            Modifiers::empty(),
        ));
    }
    assert_eq!(
        app.pending_window_commands
            .iter()
            .filter(|(_, cmd)| *cmd == WindowCommand::ToggleMaximized)
            .count(),
        1
    );
    app.native_host = None;
    driver.remove(app.window_key);
}
