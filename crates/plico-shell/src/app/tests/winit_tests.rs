use super::*;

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
    let enter = super::super::event_translate::pointer_kind_properties(
        None,
        true,
        winit::event::PointerKind::Touch(finger_id),
    );
    let press = super::super::event_translate::button_source_properties(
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

#[test]
fn wayland_windows_report_that_visibility_requires_surface_recreation() {
    let surface = NonNull::from(&()).cast();
    let handle = RawWindowHandle::Wayland(WaylandWindowHandle::new(surface));
    assert!(!window_capabilities(Some(handle)).mutable_visibility);
    assert!(window_capabilities(None).mutable_visibility);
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
