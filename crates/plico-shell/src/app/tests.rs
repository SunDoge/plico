mod clipboard;
#[cfg(all(target_os = "linux", feature = "wgpu"))]
mod gpu_recovery;
use super::event_translate::{
    FrameWake, allowed_external_url, content_pointer_position, frame_wake, namespaced_pointer_id,
    physical_key_name, pointer_source_properties, printable_key_text, resize_direction_at,
    scheduled_frame_wake, unconsumed_key_text, update_present_retry, window_capabilities,
};
use super::*;
use peniko::Color;
use plico_renderer::PointerType;

#[test]
fn frame_wake_unifies_animation_and_deadline_scheduling() {
    let now = Instant::now();
    let future = now + std::time::Duration::from_secs(1);

    assert_eq!(frame_wake(true, Some(future), now), FrameWake::Redraw);
    assert_eq!(frame_wake(false, Some(now), now), FrameWake::Redraw);
    assert_eq!(
        frame_wake(false, Some(future), now),
        FrameWake::Deadline(future)
    );
    assert_eq!(frame_wake(false, None, now), FrameWake::Idle);
}

#[test]
fn frame_scheduler_preserves_a_deadline_when_the_source_reports_now_relative_time() {
    let now = Instant::now();
    let first = now + std::time::Duration::from_millis(16);
    let mut scheduled = None;
    assert_eq!(
        scheduled_frame_wake(true, false, None, Some(first), &mut scheduled, now, false),
        FrameWake::Deadline(first)
    );

    let wake_time = first + std::time::Duration::from_millis(1);
    let moving_deadline = wake_time + std::time::Duration::from_millis(16);
    assert_eq!(
        scheduled_frame_wake(
            true,
            false,
            None,
            Some(moving_deadline),
            &mut scheduled,
            wake_time,
            false
        ),
        FrameWake::Redraw
    );
    assert_eq!(scheduled, None);
}
use plico_renderer::source::KeyLocation;
#[cfg(all(target_os = "linux", feature = "wgpu"))]
use plico_renderer::text::TextContext;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Waker;
use winit::event::PointerSource;
use winit::keyboard::{Key, NamedKey};
use winit::raw_window_handle::WaylandWindowHandle;
use winit::window::{ImeHint, ImePurpose as WinitImePurpose};

#[test]
fn custom_decoration_edges_map_to_native_resize_directions() {
    let direction = |x, y| {
        resize_direction_at(
            Point { x, y },
            900.0,
            600.0,
            CUSTOM_DECORATION_RESIZE_BORDER,
            plico_renderer::WindowResizeEdges::all(),
        )
    };

    assert_eq!(direction(0.0, 0.0), Some(ResizeDirection::NorthWest));
    assert_eq!(direction(899.0, 0.0), Some(ResizeDirection::NorthEast));
    assert_eq!(direction(0.0, 599.0), Some(ResizeDirection::SouthWest));
    assert_eq!(direction(899.0, 599.0), Some(ResizeDirection::SouthEast));
    assert_eq!(direction(3.0, 300.0), Some(ResizeDirection::West));
    assert_eq!(direction(897.0, 300.0), Some(ResizeDirection::East));
    assert_eq!(direction(450.0, 3.0), Some(ResizeDirection::North));
    assert_eq!(direction(450.0, 597.0), Some(ResizeDirection::South));
    assert_eq!(direction(11.0, 300.0), Some(ResizeDirection::West));
    assert_eq!(direction(889.0, 300.0), Some(ResizeDirection::East));
    assert_eq!(direction(13.0, 300.0), None);
    assert_eq!(direction(450.0, 300.0), None);
    assert_eq!(direction(-1.0, 300.0), None);
}

#[test]
fn linux_csd_pointer_coordinates_are_relative_to_content() {
    let physical = PhysicalPosition::new(40., 60.);
    assert_eq!(
        content_pointer_position(physical, 2., [14., 14.]),
        Point { x: 6., y: 16. }
    );
    assert_eq!(
        content_pointer_position(physical, 2., [0., 0.]),
        Point { x: 20., y: 30. }
    );
}

#[test]
fn native_pointer_sources_keep_identity_and_pressure() {
    let first = pointer_source_properties(
        None,
        true,
        &PointerSource::Touch {
            finger_id: winit::event::FingerId::from_raw(7),
            force: Some(winit::event::Force::Normalized(0.75)),
        },
    );
    let second = pointer_source_properties(
        None,
        false,
        &PointerSource::Touch {
            finger_id: winit::event::FingerId::from_raw(8),
            force: None,
        },
    );

    let finger_id = winit::event::FingerId::from_raw(7);
    let enter = super::event_translate::pointer_kind_properties(
        None,
        true,
        winit::event::PointerKind::Touch(finger_id),
    );
    let press = super::event_translate::button_source_properties(
        None,
        true,
        &winit::event::ButtonSource::Touch {
            finger_id,
            force: Some(winit::event::Force::Normalized(0.75)),
        },
    );
    assert_eq!(enter.id, first.id);
    assert_eq!(enter.pressure, None);
    assert_eq!(press, first);

    assert_eq!(first.pointer_type, PointerType::Touch);
    assert_eq!(first.pressure, Some(0.75));
    assert!(first.primary);
    assert!(!second.primary);
    assert_ne!(first.id, second.id);
    assert_ne!(first.id, namespaced_pointer_id(0, 1));
}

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
    app.effect_completion_tx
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
fn wayland_windows_report_that_visibility_requires_surface_recreation() {
    let surface = NonNull::from(&()).cast();
    let handle = RawWindowHandle::Wayland(WaylandWindowHandle::new(surface));
    assert!(!window_capabilities(Some(handle)).mutable_visibility);
    assert!(window_capabilities(None).mutable_visibility);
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
fn named_editing_keys_use_dom_compatible_names() {
    use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};

    assert_eq!(
        logical_key_name(&Key::Named(NamedKey::Backspace)),
        "Backspace"
    );
    assert_eq!(logical_key_name(&Key::Named(NamedKey::Delete)), "Delete");
    assert_eq!(logical_key_name(&Key::Named(NamedKey::Enter)), "Enter");
    assert_eq!(logical_key_name(&Key::Character(" ".into())), " ");
    assert_eq!(logical_key_name(&Key::Character("a".into())), "a");
    assert_eq!(physical_key_name(PhysicalKey::Code(KeyCode::KeyK)), "KeyK");
    assert!(
        physical_key_name(PhysicalKey::Unidentified(NativeKeyCode::Unidentified))
            .starts_with("Unidentified(")
    );
    assert_eq!(printable_key_text("a"), Some("a".into()));
    assert_eq!(printable_key_text("\u{8}"), None);
    assert_eq!(printable_key_text("\u{7f}"), None);
    assert_eq!(
        committed_key_text(
            Some("q"),
            Some("@"),
            Modifiers::CONTROL | Modifiers::ALT,
            false,
        ),
        Some("@".into())
    );
    assert_eq!(
        committed_key_text(Some("a"), Some("\u{1}"), Modifiers::CONTROL, false),
        None
    );
    assert_eq!(
        committed_key_text(Some("a"), Some("a"), Modifiers::default(), true),
        None,
        "physical key text must not race the active IME composition"
    );
    assert_eq!(KeyLocation::Standard.dom_code(), 0);
    assert_eq!(KeyLocation::Numpad.dom_code(), 3);

    let mut response = EventResponse::handled();
    assert_eq!(
        unconsumed_key_text(Some("x".into()), &response),
        Some("x".into())
    );
    response.consume_key_text = true;
    assert_eq!(unconsumed_key_text(Some("x".into()), &response), None);
}

#[test]
fn mouse_history_buttons_are_delivered_as_navigation_keys() {
    use winit::event::MouseButton;

    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    app.handle_pointer_button(
        PhysicalPosition::new(12.0, 8.0),
        ButtonSource::Mouse(MouseButton::Back),
        ElementState::Pressed,
        PointerProperties::default(),
    );
    app.handle_pointer_button(
        PhysicalPosition::new(12.0, 8.0),
        ButtonSource::Mouse(MouseButton::Back),
        ElementState::Released,
        PointerProperties::default(),
    );

    let events = events.lock().unwrap();
    assert_eq!(events.len(), 2);
    for (event, phase) in events.iter().zip([KeyPhase::Down, KeyPhase::Up]) {
        let UiEvent::Key(event) = event else {
            panic!("history button must not enter the pointer capture path");
        };
        assert_eq!(event.phase, phase);
        assert_eq!(event.key, "BrowserBack");
        assert!(event.code.is_empty());
        assert!(event.modifiers.is_empty());
    }
}

#[test]
fn extra_mouse_button_uses_its_own_pointer_bit() {
    use winit::event::MouseButton;

    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    for state in [ElementState::Pressed, ElementState::Released] {
        app.handle_pointer_button(
            PhysicalPosition::new(12., 8.),
            ButtonSource::Mouse(MouseButton::Button8),
            state,
            PointerProperties::default(),
        );
    }
    let events = events.lock().unwrap();
    let [UiEvent::Pointer(down), UiEvent::Pointer(up)] = events.as_slice() else {
        panic!("expected exactly two pointer transitions");
    };
    assert_eq!(down.button, Some(PointerButton::Other(7)));
    assert_eq!(up.button, down.button);
    assert_eq!((down.buttons, up.buttons), (1 << 7, 0));
}

#[test]
fn failed_present_gets_one_recovery_frame_without_a_busy_loop() {
    let mut pending = false;
    assert!(update_present_retry(false, &mut pending));
    assert!(!update_present_retry(false, &mut pending));
    assert!(!update_present_retry(true, &mut pending));
    assert!(!pending);
    assert!(update_present_retry(false, &mut pending));
}

#[test]
fn ime_cursor_rect_is_logical_and_never_empty() {
    let (position, size) = ime_cursor_rect(Some([12.5, 20.0, 12.5, 38.0]));
    assert_eq!(position, winit::dpi::LogicalPosition::new(12.5, 20.0));
    assert_eq!(size, winit::dpi::LogicalSize::new(1.0, 18.0));

    let (position, size) = ime_cursor_rect(None);
    assert_eq!(position, winit::dpi::LogicalPosition::new(0.0, 0.0));
    assert_eq!(size, winit::dpi::LogicalSize::new(1.0, 1.0));
}

#[test]
fn ime_snapshot_maps_backend_neutral_purpose_and_hints_to_winit() {
    let state = crate::ImeState {
        client_id: 7,
        cursor_area: [0.0, 0.0, 1.0, 16.0],
        surrounding_text: "hello".into(),
        surrounding_cursor: 5,
        surrounding_anchor: 5,
        selection_utf16: 5..5,
        selection_reversed: false,
        marked_range_utf16: None,
        purpose: plico_renderer::WidgetImePurpose::Terminal,
        multiline: true,
        completion: true,
        spellcheck: false,
    };

    let (hint, purpose) = ime_hint_and_purpose(Some(&state));
    assert!(hint.contains(ImeHint::MULTILINE));
    assert!(hint.contains(ImeHint::COMPLETION));
    assert!(!hint.contains(ImeHint::SPELLCHECK));
    assert_eq!(purpose, WinitImePurpose::Terminal);
}

#[test]
fn ime_session_restarts_only_when_focus_moves_between_distinct_text_clients() {
    let state = |client_id| crate::ImeState {
        client_id,
        cursor_area: [0.0, 0.0, 1.0, 16.0],
        surrounding_text: String::new(),
        surrounding_cursor: 0,
        surrounding_anchor: 0,
        selection_utf16: 0..0,
        selection_reversed: false,
        marked_range_utf16: None,
        purpose: plico_renderer::WidgetImePurpose::Normal,
        multiline: false,
        completion: true,
        spellcheck: true,
    };
    let first = state(7);
    let same = state(7);
    let second = state(8);

    assert!(!ime_client_changed(None, Some(&first)));
    assert!(!ime_client_changed(Some(&first), None));
    assert!(!ime_client_changed(Some(&first), Some(&same)));
    assert!(ime_client_changed(Some(&first), Some(&second)));
}

#[test]
fn ime_composition_state_follows_windows_and_wayland_event_sequences() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events)));

    app.dispatch_event(UiEvent::Ime(ImeEvent::Enabled));
    assert!(!app.ime_composing);

    // Both Win32 IMM and Wayland text-input-v3 may replace an active preedit
    // without an intervening Disabled event.
    app.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "かな".into(),
        cursor: Some((3, 6)),
    }));
    assert!(app.ime_composing);
    app.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "仮名".into(),
        cursor: Some((6, 6)),
    }));
    assert!(app.ime_composing);

    // Windows Japanese IMEs commonly clear preedit before delivering the
    // result string. Treat either half of that sequence as ending preedit.
    app.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: String::new(),
        cursor: None,
    }));
    assert!(!app.ime_composing);
    app.dispatch_event(UiEvent::Ime(ImeEvent::Commit("仮名".into())));
    assert!(!app.ime_composing);

    app.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "한".into(),
        cursor: Some((3, 3)),
    }));
    assert!(app.ime_composing);
    app.dispatch_event(UiEvent::Ime(ImeEvent::Disabled));
    assert!(!app.ime_composing);
}

#[cfg(target_os = "linux")]
#[test]
fn pointer_selection_receives_marked_text_before_linux_resets_the_session() {
    use winit::event::MouseButton;

    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    app.ime_composing = true;

    app.handle_pointer_button(
        PhysicalPosition::new(12.0, 8.0),
        ButtonSource::Mouse(MouseButton::Left),
        ElementState::Pressed,
        PointerProperties::default(),
    );

    let events = events.lock().unwrap();
    assert!(matches!(
        events.first(),
        Some(UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Down,
            ..
        }))
    ));
    assert!(matches!(
        events.get(1),
        Some(UiEvent::Ime(ImeEvent::Preedit { text, cursor: None })) if text.is_empty()
    ));
    assert!(!app.ime_composing);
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

#[cfg(all(target_os = "linux", feature = "wgpu"))]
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
    app.ime_composing = true;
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

    assert!(!app.ime_composing);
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

#[cfg(target_os = "linux")]
#[test]
fn wayland_lead_requires_repeated_misses_and_stays_one_shot() {
    use std::time::Duration;
    for hz in [60., 75., 120., 240.] {
        let mut lead = event_translate::WaylandLead::default();
        let step = Duration::from_secs_f64(1. / hz);
        let start = Instant::now();
        let cost = step / 4;
        lead.arm(start, start + cost, Some(hz), None);
        assert_eq!(
            lead.poll(start + step, true),
            FrameWake::Deadline(start + step + cost / 2)
        );
        assert_eq!(lead.poll(start + step * 2, true), FrameWake::Idle);
        assert!(!lead.pipelined);
        let next = start + step * 2;
        lead.arm(next, next + cost, Some(hz), None);
        assert_eq!(lead.poll(next + step * 2, true), FrameWake::Idle);
        assert!(lead.pipelined);
        let third = next + step * 2;
        lead.arm(third, third + cost, Some(hz), None);
        assert_eq!(lead.poll(third + step * 2, true), FrameWake::Redraw);
        assert_eq!(lead.poll(third + step * 3, true), FrameWake::Idle);
        for _ in 0..16 {
            lead.arm(start, start + cost, Some(hz), None);
            lead.callback();
            assert_eq!(lead.poll(next, true), FrameWake::Idle);
        }
        assert!(lead.pipelined);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn wayland_lead_uses_scanout_phase_and_rejects_stale_or_missing_samples() {
    use std::time::Duration;
    let mut lead = event_translate::WaylandLead::default();
    let ms = Duration::from_millis;
    let at = Instant::now();
    let start = at + ms(1);
    let submitted = start + ms(4);
    lead.arm(start, submitted, Some(60.), Some((at, ms(10))));
    assert_eq!(lead.poll(start, true), FrameWake::Deadline(at + ms(12)));
    lead.arm(start, submitted, Some(60.), Some((at, Duration::ZERO)));
    assert_eq!(
        lead.poll(start, true),
        FrameWake::Deadline(at + Duration::from_secs_f64(1. / 60.) + ms(2))
    );
    lead.arm(at + ms(100), at + ms(101), None, Some((at, ms(10))));
    assert_eq!(lead.poll(at + ms(130), true), FrameWake::Idle);
    lead.arm(start, submitted, None, None);
    assert_eq!(lead.poll(start, true), FrameWake::Idle);
}

#[cfg(target_os = "linux")]
#[test]
fn wayland_lead_stops_on_idle_slow_frames_and_output_change() {
    let mut lead = event_translate::WaylandLead::default();
    let start = Instant::now();
    let later = start + std::time::Duration::from_millis(20);
    lead.arm(start, start, Some(120.), None);
    assert_eq!(lead.poll(later, false), FrameWake::Idle);
    assert_eq!(lead.poll(later, true), FrameWake::Idle);
    lead.arm(start, later, Some(120.), None);
    assert_eq!(lead.poll(later, true), FrameWake::Idle);
    lead.pipelined = true;
    lead.arm(start, start, Some(60.), None);
    assert!(!lead.pipelined);
    lead.cancel();
    assert_eq!(lead.poll(later, true), FrameWake::Idle);
}

#[test]
fn animation_requests_follow_redraws_without_a_second_refresh_deadline() {
    let mut now = Instant::now();
    let mut scheduled = None;
    for hz in [60., 144., 240., 120.] {
        let interval = std::time::Duration::from_secs_f64(1. / hz);
        // A skipped frame has no compositor callback. Once a frame is
        // presented again even an early tick must be allowed through.
        let retry = now + interval;
        assert_eq!(
            scheduled_frame_wake(true, true, Some(retry), None, &mut scheduled, now, false),
            FrameWake::Deadline(retry)
        );
        now = retry;
        for elapsed in [interval / 2, interval, interval * 2] {
            now += elapsed;
            assert_eq!(
                scheduled_frame_wake(true, true, None, None, &mut scheduled, now, false),
                FrameWake::Redraw
            );
            assert_eq!(scheduled, None);
        }
        assert_eq!(
            scheduled_frame_wake(false, true, None, None, &mut scheduled, now, false),
            FrameWake::Idle
        );
    }
}

#[test]
fn skipped_present_keeps_animation_paced_without_polling() {
    let now = Instant::now();
    let deadline = now + std::time::Duration::from_millis(8);
    let mut scheduled = None;
    for _ in 0..3 {
        assert_eq!(
            scheduled_frame_wake(true, true, Some(deadline), None, &mut scheduled, now, false),
            FrameWake::Deadline(deadline)
        );
    }
    assert_eq!(
        scheduled_frame_wake(
            true,
            true,
            Some(deadline),
            None,
            &mut scheduled,
            deadline,
            false
        ),
        FrameWake::Redraw
    );
    assert_eq!(
        scheduled_frame_wake(
            true,
            false,
            Some(deadline),
            None,
            &mut scheduled,
            now,
            false
        ),
        FrameWake::Idle
    );
}

#[test]
fn restricted_edges_project_corners_onto_allowed_resize_axes() {
    use plico_renderer::WindowResizeEdges as Edges;
    let at = |x, y, edges| resize_direction_at(Point { x, y }, 900., 600., 12., edges);
    let vertical = Edges::TOP | Edges::BOTTOM;
    assert_eq!(at(0., 0., vertical), Some(ResizeDirection::North));
    assert_eq!(at(899., 599., vertical), Some(ResizeDirection::South));
    assert_eq!(at(0., 300., vertical), None);
    assert_eq!(at(899., 300., vertical), None);
    assert_eq!(at(899., 599., Edges::RIGHT), Some(ResizeDirection::East));
    assert_eq!(at(0., 0., Edges::BOTTOM), None);
    assert_eq!(at(0., 599., Edges::BOTTOM), Some(ResizeDirection::South));
    assert_eq!(at(899., 599., Edges::empty()), None);
}

#[test]
fn invisible_windows_stop_frame_timers_and_resume_with_one_fresh_frame() {
    let now = Instant::now();
    let future = now + std::time::Duration::from_secs(1);
    let mut scheduled = Some(future);
    for (animation, deadline) in [(true, None), (false, Some(now)), (false, Some(future))] {
        assert_eq!(
            scheduled_frame_wake(false, animation, None, deadline, &mut scheduled, now, false),
            FrameWake::Idle
        );
        assert_eq!(scheduled, None);
    }
    assert_eq!(
        scheduled_frame_wake(true, true, None, None, &mut scheduled, now, false),
        FrameWake::Redraw
    );
    assert_eq!(
        scheduled_frame_wake(true, false, None, Some(future), &mut scheduled, now, false),
        FrameWake::Deadline(future)
    );
    assert_eq!(
        scheduled_frame_wake(
            true,
            false,
            None,
            Some(future),
            &mut scheduled,
            future,
            false
        ),
        FrameWake::Redraw
    );
}

#[test]
fn maintenance_wakes_host_without_suppressing_frames_or_earlier_timers() {
    let now = Instant::now();
    let at = |ms| now + std::time::Duration::from_millis(ms);
    let deadline = |strict: Option<Instant>, maintenance| {
        let mut schedule = WakeSchedule::default();
        schedule.add(WindowWake {
            frame: strict.map_or(FrameWake::Idle, FrameWake::Deadline),
            maintenance,
        });
        schedule.deadline()
    };
    assert_eq!(deadline(None, None), None);
    assert_eq!(deadline(None, Some(at(2000))), Some(at(2000)));
    assert_eq!(deadline(Some(at(1900)), Some(at(2000))), Some(at(1900)));
    assert_eq!(deadline(Some(at(2200)), Some(at(2000))), Some(at(2200)));
    assert_eq!(deadline(Some(at(2201)), Some(at(2000))), Some(at(2000)));
    assert_eq!(deadline(Some(at(2201)), None), Some(at(2201)));
}

#[test]
fn maintenance_reuses_the_event_loop_wake_across_windows() {
    let now = Instant::now();
    let at = |ms| now + std::time::Duration::from_millis(ms);
    let cleanup = |ms| WindowWake {
        frame: FrameWake::Idle,
        maintenance: Some(at(ms)),
    };
    let ui = |ms| WindowWake {
        frame: FrameWake::Deadline(at(ms)),
        maintenance: None,
    };
    for order in [[2000, 2100, 2400], [2400, 2100, 2000], [2100, 2400, 2000]] {
        let mut schedule = WakeSchedule::default();
        for ms in order {
            schedule.add(cleanup(ms));
        }
        schedule.add(cleanup(2000));
        assert_eq!(schedule.deadline(), Some(at(2100)));
        schedule.add(ui(2160));
        assert_eq!(schedule.deadline(), Some(at(2160)));
        // HUD and popup timers participate with the same strict semantics.
        schedule.require(Some(at(1970)));
        assert_eq!(schedule.deadline(), Some(at(1970)));
    }
}

#[cfg(all(target_os = "linux", feature = "wgpu"))]
#[test]
#[ignore = "requires an X11 display and working wgpu adapter (can run under Xvfb)"]
fn native_resize_uses_latest_extent_and_draws_once_in_single_and_multi_window_paths() {
    use winit::platform::x11::EventLoopBuilderExtX11;
    struct CountingSource {
        frames: Arc<AtomicUsize>,
        polls: Arc<AtomicUsize>,
        capture: Arc<Mutex<Option<crate::ScreenshotRequest>>>,
        captured: Arc<AtomicBool>,
        visibility: Arc<Mutex<Vec<bool>>>,
    }
    impl FrameSource for CountingSource {
        fn prepare_layout(
            &mut self,
            _: &mut TextContext,
            _: u32,
            _: u32,
        ) -> Result<(), plico_renderer::FrameSourceError> {
            self.frames.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn handle_event(&mut self, event: UiEvent) -> EventResponse {
            if let UiEvent::WindowMetrics(metrics) = event {
                self.visibility.lock().unwrap().push(metrics.occluded);
            }
            EventResponse::IGNORED
        }
        fn poll_async(&mut self) -> bool {
            self.polls.fetch_add(1, Ordering::SeqCst);
            true
        }
        fn take_screenshot_request(&mut self) -> Option<crate::ScreenshotRequest> {
            self.capture.lock().unwrap().take()
        }
        fn complete_screenshot(
            &mut self,
            _: &std::path::Path,
            result: Result<std::path::PathBuf, String>,
        ) {
            assert!(result.is_ok(), "hidden capture failed: {result:?}");
            self.captured.store(true, Ordering::SeqCst);
        }
        fn base_color(&self) -> Color {
            Color::BLACK
        }
    }
    struct Probe {
        app: App,
        frames: Arc<AtomicUsize>,
        checked: Arc<AtomicBool>,
        polls: Arc<AtomicUsize>,
        capture: Arc<Mutex<Option<crate::ScreenshotRequest>>>,
        captured: Arc<AtomicBool>,
        visibility: Arc<Mutex<Vec<bool>>>,
    }
    impl ApplicationHandler for Probe {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            self.app.can_create_surfaces(event_loop);
            let shell = self.app.state.as_ref().expect("native window initialized");
            let id = shell.window().id();
            let actual = shell.window().surface_size();
            assert!(actual.width > 80 && actual.height > 80);
            let stale = PhysicalSize::new(actual.width - 40, actual.height - 40);
            let event = || WindowEvent::SurfaceResized(stale);
            // Simulate a renderer that has not caught up with native geometry,
            // followed by an already superseded queued native resize event.
            self.app
                .state
                .as_mut()
                .unwrap()
                .resize(actual.width - 20, actual.height - 20);
            let before = self.frames.load(Ordering::SeqCst);
            self.app.window_event(event_loop, id, event());
            assert_eq!(
                self.app.state.as_ref().unwrap().size(),
                (actual.width, actual.height)
            );
            assert_eq!(
                self.frames.load(Ordering::SeqCst),
                before + 1,
                "single-window resize draws before returning from the event"
            );
            self.app.window_event(event_loop, id, event());
            self.app.window_event(
                event_loop,
                id,
                WindowEvent::SurfaceResized(PhysicalSize::new(0, 0)),
            );
            assert_eq!(
                self.frames.load(Ordering::SeqCst),
                before + 1,
                "stale/duplicate/minimized events do not draw again"
            );
            assert_eq!(self.app.window_metrics.physical_width, actual.width);
            assert_eq!(self.app.window_metrics.physical_height, actual.height);

            // Multi-window dispatch uses the same handler but draws only after
            // extensions have observed and processed the new window metrics.
            self.app
                .state
                .as_mut()
                .unwrap()
                .resize(stale.width, stale.height);
            assert!(self.app.handle_window_event(event_loop, id, event()));
            assert_eq!(self.frames.load(Ordering::SeqCst), before + 1);
            assert!(!self.app.handle_window_event(event_loop, id, event()));
            self.app.redraw();
            assert_eq!(self.frames.load(Ordering::SeqCst), before + 2);
            assert_eq!(
                self.app.state.as_ref().unwrap().size(),
                (actual.width, actual.height)
            );
            let shell = self.app.state.as_mut().unwrap();
            let deadline = shell
                .maintain(Instant::now())
                .expect("Linux idle maintenance armed");
            assert_eq!(
                shell.maintain(deadline),
                None,
                "one-shot maintenance is consumed"
            );
            assert_eq!(
                self.frames.load(Ordering::SeqCst),
                before + 2,
                "idle maintenance does not draw or re-declare the view"
            );
            self.app.redraw();
            assert!(
                self.app
                    .state
                    .as_mut()
                    .unwrap()
                    .maintain(Instant::now())
                    .is_some(),
                "drawing after trim restores the surface and rearms maintenance"
            );
            self.visibility.lock().unwrap().clear();
            for _ in 0..2 {
                self.app
                    .handle_window_event(event_loop, id, WindowEvent::Occluded(true));
            }
            assert_eq!(*self.visibility.lock().unwrap(), [true]);
            let before_occluded = self.frames.load(Ordering::SeqCst);
            let polls = self.polls.load(Ordering::SeqCst);
            assert!(
                self.app.poll_background_work(),
                "background services keep draining"
            );
            assert_eq!(self.polls.load(Ordering::SeqCst), polls + 1);
            self.app.redraw();
            assert_eq!(
                self.frames.load(Ordering::SeqCst),
                before_occluded + 1,
                "declarations still settle host work/captures while occluded"
            );
            assert_eq!(
                self.app.state.as_mut().unwrap().maintain(Instant::now()),
                None,
                "an occluded redraw must not restore GPU targets or rearm idle maintenance"
            );
            assert!(!self.app.present_retry_pending);
            assert!(self.app.skipped_present_deadline.is_none());
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("occluded.png");
            *self.capture.lock().unwrap() = Some(crate::ScreenshotRequest {
                file: std::fs::File::create(&path).unwrap(),
                path: path.clone(),
            });
            self.app.redraw();
            assert!(self.captured.load(Ordering::SeqCst));
            let image = image::open(&path).unwrap();
            assert_eq!(
                (image.width(), image.height()),
                (actual.width, actual.height)
            );
            assert_eq!(
                self.app.state.as_mut().unwrap().maintain(Instant::now()),
                None,
                "an explicit capture must not start invisible presentation retries"
            );
            self.app
                .handle_window_event(event_loop, id, WindowEvent::Occluded(false));
            assert_eq!(*self.visibility.lock().unwrap(), [true, false]);
            self.app.redraw();
            assert!(
                self.app
                    .state
                    .as_mut()
                    .unwrap()
                    .maintain(Instant::now())
                    .is_some(),
                "visibility restoration presents a fresh frame and rearms maintenance"
            );
            // Keep the native window mapped so a no-op driver present cannot
            // make this pass accidentally: lifecycle must gate it on its own.
            let capabilities = WindowCapabilities {
                mutable_visibility: true,
            };
            assert_eq!(
                self.app
                    .lifecycle
                    .transition(WindowIntent::Hide, capabilities),
                Some(WindowEffect::SetVisible(false))
            );
            self.app.state.as_mut().unwrap().trim_gpu_cache();
            self.app.redraw();
            assert_eq!(
                self.app.state.as_mut().unwrap().maintain(Instant::now()),
                None,
                "a hidden lifecycle must suppress presentation even before OS occlusion arrives"
            );
            assert_eq!(
                self.app
                    .lifecycle
                    .transition(WindowIntent::Show, capabilities),
                Some(WindowEffect::SetVisible(true))
            );
            self.app.state.as_mut().unwrap().invalidate_presentation();
            self.app.redraw();
            assert!(
                self.app
                    .state
                    .as_mut()
                    .unwrap()
                    .maintain(Instant::now())
                    .is_some()
            );
            self.checked.store(true, Ordering::SeqCst);
            event_loop.exit();
        }
        fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }
    let visibility = Arc::new(Mutex::new(Vec::new()));
    let frames = Arc::new(AtomicUsize::new(0));
    let polls = Arc::new(AtomicUsize::new(0));
    let capture = Arc::new(Mutex::new(None));
    let captured = Arc::new(AtomicBool::new(false));
    let checked = Arc::new(AtomicBool::new(false));
    let mut builder = EventLoop::builder();
    builder.with_x11().with_any_thread(true);
    let event_loop = builder.build().unwrap();
    event_loop
        .run_app(Probe {
            app: App::with_size(
                Box::new(CountingSource {
                    visibility: visibility.clone(),
                    frames: frames.clone(),
                    polls: polls.clone(),
                    capture: capture.clone(),
                    captured: captured.clone(),
                }),
                320,
                240,
            ),
            frames,
            visibility,
            checked: checked.clone(),
            polls,
            capture,
            captured,
        })
        .unwrap();
    assert!(checked.load(Ordering::SeqCst));
}

#[test]
fn drawable_wait_suspends_only_continuous_animation_and_preserves_timer_work() {
    let now = Instant::now();
    let deadline = now + std::time::Duration::from_millis(16);
    let mut scheduled = Some(deadline);
    for elapsed in 0..4 {
        assert_eq!(
            scheduled_frame_wake(
                true,
                true,
                None,
                None,
                &mut scheduled,
                now + std::time::Duration::from_millis(elapsed * 16),
                true
            ),
            FrameWake::Idle,
            "display ticks must not keep rebuilding while a drawable is pending"
        );
        assert_eq!(scheduled, None);
    }
    // The worker's proxy wake requests the recovery redraw independently. Once
    // it presents, normal animation scheduling becomes eligible again.
    assert_eq!(
        scheduled_frame_wake(true, true, None, None, &mut scheduled, now, false),
        FrameWake::Redraw
    );
    // A one-shot source timer is semantic work, not a paced animation loop.
    assert_eq!(
        scheduled_frame_wake(true, false, None, Some(deadline), &mut scheduled, now, true),
        FrameWake::Deadline(deadline)
    );
    assert_eq!(
        scheduled_frame_wake(
            true,
            false,
            None,
            Some(deadline),
            &mut scheduled,
            deadline,
            true
        ),
        FrameWake::Redraw
    );
    assert_eq!(
        scheduled_frame_wake(false, true, None, None, &mut scheduled, deadline, true),
        FrameWake::Idle
    );
}

#[cfg(all(target_os = "linux", feature = "wgpu"))]
#[test]
#[ignore = "requires an alpha-capable X11 surface and a working wgpu adapter"]
fn native_underlays_follow_acceptance_skips_and_surface_teardown() {
    use plico_renderer::Scene;
    use plico_renderer::platform::{EmbeddedViewKey, EmbeddedViewPlacement};
    use std::cell::Cell;
    use winit::platform::x11::EventLoopBuilderExtX11;

    struct SourceProbe {
        key: EmbeddedViewKey,
        mounted: bool,
        invalid: Rc<Cell<bool>>,
        cover_x: Rc<Cell<f64>>,
    }
    impl FrameSource for SourceProbe {
        fn set_embedded_view_underlays(&mut self, views: &[EmbeddedViewKey]) {
            self.mounted = views.contains(&self.key);
        }

        fn composited_embedded_views(&self) -> Vec<EmbeddedViewPlacement> {
            if !self.mounted {
                return Vec::new();
            }
            vec![EmbeddedViewPlacement {
                key: self.key,
                frame: [20., 20., 100., 80.],
                clip: [20., 20., 100., 80.],
                layout_size: [80., 60.],
                radii: [0.; 4],
                corner_smoothing: 1.,
                covers: vec![[self.cover_x.get(), 20., 100., 80.]],
                opacity: 1.,
                interactive: true,
            }]
        }

        fn paint_scene(
            &mut self,
            scene: &mut Scene,

            _: &mut TextContext,
            _: (u32, u32),
            scale: f64,
        ) {
            *scene = Scene::new();
            if self.mounted || self.invalid.get() {
                scene.erase(
                    kurbo::Affine::scale(scale),
                    &kurbo::Rect::new(20., 20., 100., 80.),
                    if self.invalid.get() { -1. } else { 1. },
                );
            }
        }

        fn base_color(&self) -> Color {
            Color::WHITE
        }
    }

    struct RecordingHost {
        key: EmbeddedViewKey,
        ready: Rc<Cell<bool>>,
        updates: Rc<RefCell<Vec<Vec<EmbeddedViewPlacement>>>>,
    }
    impl EmbeddedViewHost for RecordingHost {
        fn mounted_views(&self) -> Vec<EmbeddedViewKey> {
            self.ready.get().then_some(self.key).into_iter().collect()
        }

        fn place_views(&mut self, placements: &[EmbeddedViewPlacement], _: f64) {
            self.updates.borrow_mut().push(placements.to_vec());
        }
    }

    struct Probe {
        key: EmbeddedViewKey,
        invalid: Rc<Cell<bool>>,
        ready: Rc<Cell<bool>>,
        cover_x: Rc<Cell<f64>>,
        checked: Arc<AtomicBool>,
    }
    impl ApplicationHandler for Probe {
        fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
            let mut app = App::with_options(
                Box::new(SourceProbe {
                    key: self.key,
                    mounted: false,
                    invalid: self.invalid.clone(),
                    cover_x: self.cover_x.clone(),
                }),
                WindowOptions::new()
                    .initial_inner_size(160, 120)
                    .background(plico_renderer::platform::WindowBackground::Transparent),
            );
            app.create_surface(event_loop).unwrap();
            let window_id = app.state.as_ref().unwrap().window().id();
            let window_key = app.window_key;
            let updates = Rc::new(RefCell::new(Vec::new()));
            let mut windows = HashMap::from([(window_id, app)]);
            let mut hidden = HashMap::new();
            let mut context = ExtensionContext {
                host: ContextHost::Winit {
                    windows: &mut windows,
                    hidden_windows: &mut hidden,
                    event_loop,
                },
            };
            assert!(context.attach_embedded_view_host(
                window_key,
                Box::new(RecordingHost {
                    key: self.key,
                    ready: self.ready.clone(),
                    updates: updates.clone(),
                }),
            ));

            let app = windows.get_mut(&window_id).unwrap();
            app.redraw();
            assert_eq!(updates.borrow().len(), 1);

            self.cover_x.set(45.);
            self.invalid.set(true);
            app.redraw();
            assert_eq!(
                updates.borrow().len(),
                1,
                "rejected scene never changes placement"
            );

            self.invalid.set(false);
            app.redraw();
            assert_eq!(updates.borrow().len(), 2);
            let [inset_x, _] = app.state.as_ref().unwrap().content_offset();
            assert_eq!(updates.borrow()[1][0].covers[0][0], 45. + inset_x);

            self.cover_x.set(55.);
            app.redraw();
            assert!(app.state.as_ref().unwrap().present_skipped());
            assert_eq!(updates.borrow().len(), 3);
            assert_eq!(updates.borrow()[2][0].covers[0][0], 55. + inset_x);
            app.redraw();
            assert_eq!(
                updates.borrow().len(),
                3,
                "equal accepted geometry is coalesced"
            );

            self.ready.set(false);
            assert!(
                app.poll_background_work(),
                "withdrawal wakes a static source"
            );
            app.redraw();
            assert!(updates.borrow()[3].is_empty());

            self.ready.set(true);
            app.redraw();
            app.destroy_surfaces(event_loop);
            assert_eq!(updates.borrow().len(), 6);
            assert!(updates.borrow()[5].is_empty());
            self.checked.store(true, Ordering::SeqCst);
            event_loop.exit();
        }

        fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    let checked = Arc::new(AtomicBool::new(false));
    let mut builder = EventLoop::builder();
    builder.with_x11().with_any_thread(true);
    builder
        .build()
        .unwrap()
        .run_app(Probe {
            key: EmbeddedViewKey::from_parts(1, 1).unwrap(),
            invalid: Rc::new(Cell::new(false)),
            ready: Rc::new(Cell::new(true)),
            cover_x: Rc::new(Cell::new(40.)),
            checked: checked.clone(),
        })
        .unwrap();
    assert!(checked.load(Ordering::SeqCst));
}

#[cfg(target_os = "linux")]
#[test]
fn window_drag_uses_one_live_press_and_keeps_its_origin() {
    use winit::event::MouseButton;
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    let props = PointerProperties::default();
    let button = |app: &mut App, state| {
        app.handle_pointer_button(
            PhysicalPosition::new(0., 0.),
            ButtonSource::Mouse(MouseButton::Left),
            state,
            props,
        )
    };
    assert!(!app.arm_window_drag());
    button(&mut app, ElementState::Pressed);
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
    button(&mut app, ElementState::Pressed);
    assert!(app.arm_window_drag());
    button(&mut app, ElementState::Released);
    assert!(!app.arm_window_drag());
    assert!(!app.take_window_drag(props.id, far));
}

#[cfg(all(target_os = "linux", feature = "wgpu"))]
#[test]
fn native_window_drag_ignores_secondary_release() {
    use plico_window::Host;
    let mut app = App::new(Box::new(EventRecordingSource(Default::default())));
    let pointer = |phase, button, buttons, x| {
        UiEvent::Pointer(PointerEvent {
            phase,
            button,
            buttons,
            position: Point { x, y: 0. },
            modifiers: Default::default(),
            properties: PointerProperties::default(),
        })
    };
    let primary = button_mask(PointerButton::Primary);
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

#[cfg(all(target_os = "linux", feature = "wgpu"))]
#[test]
fn native_window_drag_keeps_pointer_input_if_the_driver_refuses() {
    use plico_window::Host;
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut app = App::new(Box::new(EventRecordingSource(events.clone())));
    let props = PointerProperties::default();
    let buttons = button_mask(PointerButton::Primary);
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
