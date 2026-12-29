use super::*;
use plico_renderer::KeyPhase;
use wl_keyboard::KeyState::{Pressed, Released, Repeated};

enum Input {
    ShiftClientRepeat,
    DisableClientRepeat,
    RestartClientRepeat,
    SwitchFocus,
    PressOnSecondWindow,
    RemoveKeyboard,
}

#[test]
fn removing_a_focused_surface_clears_focus_and_stops_key_repeat() {
    let (mut driver, worker) = spawn_compositor(move |mut display, mut dh, server, shutdown| {
        advertise(&dh);
        connect_seat_v5(&mut dh, server);
        let mut state = SeatServer::with_capability(wl_seat::Capability::Keyboard);
        let mut sent = false;
        dispatch_until_stopped(&mut display, &mut state, &shutdown, |state| {
            if !sent
                && let (Some(keyboard), Some(surface)) =
                    (state.keyboards.first(), state.toplevels.first())
            {
                focus_keyboards(std::slice::from_ref(keyboard), surface, 60, 15);
                keyboard.modifiers(2, 1, 0, 0, 0);
                keyboard.key(3, 3, 30, Pressed);
                sent = true;
            }
        });
    });
    let key = open_test_window(&mut driver);
    driver.wait_until("shifted key repeat", |driver| {
        driver.events(key).unwrap().0.iter().any(|packet| {
            matches!(&packet.event, UiEvent::Key(key) if key.repeat && key.modifiers.shift())
        })
    });
    let events = driver.remove(key);
    assert_eq!(events.0.len(), 3);
    std::assert_matches!(&events.0[0].event, UiEvent::Key(key)
        if key.phase == KeyPhase::Up && key.synthetic && !key.repeat
            && key.key == "A" && key.code == "KeyA"
            && key.text.is_none() && key.text_with_all_modifiers.is_none());
    std::assert_matches!(events.0[1].event, UiEvent::ModifiersChanged(modifiers) if modifiers.is_empty());
    assert!(matches!(events.0[2].event, UiEvent::Focus(false)));
    assert!(driver.state.next_key_repeat().is_none());
    worker.finish();
}

#[test]
fn client_repeat_stops_on_settings_focus_and_device_changes() {
    let (mut driver, worker) = spawn_compositor(move |mut display, mut dh, server, receive| {
        advertise(&dh);
        for version in [5, 10] {
            dh.create_global::<SeatServer, WlSeat, _>(version, ());
        }
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::with_capability(wl_seat::Capability::Keyboard);
        let mut initialized = false;
        loop {
            display.dispatch_clients(&mut state).unwrap();
            if let ([first, second], [old, new]) =
                (state.keyboards.as_slice(), state.toplevels.as_slice())
            {
                assert_eq!((first.version(), second.version()), (5, 10));
                if !initialized {
                    focus_keyboards(&state.keyboards, old, 100, 15);
                    first.key(3, 3, 48, Pressed); // B
                    initialized = true;
                }
                match receive.try_recv() {
                    Ok(Input::ShiftClientRepeat) => first.modifiers(4, 1, 0, 0, 0),
                    Ok(Input::DisableClientRepeat) => {
                        first.repeat_info(0, 0);
                        second.key(4, 4, 30, Pressed); // A
                        second.key(5, 5, 30, Repeated);
                    }
                    Ok(Input::RestartClientRepeat) => {
                        second.key(6, 6, 30, Released);
                        first.key(7, 7, 48, Released);
                        first.modifiers(8, 0, 0, 0, 0);
                        first.repeat_info(100, 15);
                        first.key(8, 8, 48, Pressed);
                    }
                    Ok(Input::SwitchFocus) => {
                        first.leave(9, old);
                        first.enter(10, new, 48_u32.to_ne_bytes().to_vec());
                        first.key(11, 11, 48, Released);
                    }
                    Ok(Input::PressOnSecondWindow) => first.key(12, 12, 48, Pressed),
                    Ok(Input::RemoveKeyboard) => {
                        state.seats[0].capabilities(wl_seat::Capability::empty())
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
            display.flush_clients().unwrap();
            thread::sleep(Duration::from_millis(1));
        }
    });
    let keys = [0, 1].map(plico_renderer::platform::initial_window_resource_key);
    for key in keys {
        driver.open(key, WindowOptions::new()).unwrap();
    }

    let collect = |driver: &mut WaylandLoop| {
        driver.dispatch(Some(Duration::from_millis(10))).unwrap();
        keys.into_iter()
            .enumerate()
            .flat_map(|(index, key)| {
                std::mem::take(&mut driver.events(key).unwrap().0)
                    .into_iter()
                    .map(move |event| (index, event.event))
            })
            .collect::<Vec<_>>()
    };
    let wait = |driver: &mut WaylandLoop, predicate: &dyn Fn(usize, &UiEvent) -> bool| {
        let until = Instant::now() + Duration::from_secs(2);
        loop {
            let batch = collect(driver);
            if batch.iter().any(|(index, event)| predicate(*index, event)) {
                return batch;
            }
            assert!(Instant::now() < until, "expected keyboard event");
        }
    };
    let repeated = |event: &UiEvent, expected: &str| matches!(event, UiEvent::Key(key) if key.phase == KeyPhase::Down && key.repeat && key.key == expected);
    let quiet = |driver: &mut WaylandLoop| {
        let until = Instant::now() + Duration::from_millis(65);
        while Instant::now() < until {
            assert!(
                !collect(driver)
                    .iter()
                    .any(|(_, event)| { matches!(event, UiEvent::Key(key) if key.repeat) })
            );
        }
    };

    wait(&mut driver, &|window, event| {
        window == 0 && repeated(event, "b")
    });
    worker.send(Input::ShiftClientRepeat);
    let batch = wait(&mut driver, &|window, event| {
        window == 0 && repeated(event, "B")
    });
    assert!(batch.iter().any(|(window, event)| {
        *window == 0 && matches!(event, UiEvent::TextInput(text) if text == "B")
    }));
    worker.send(Input::DisableClientRepeat);
    let batch = wait(&mut driver, &|window, event| {
        window == 0 && repeated(event, "a")
    });
    for (window, event) in batch.iter().skip_while(|(_, event)| !repeated(event, "a")) {
        assert_eq!(*window, 0);
        assert!(!repeated(event, "B"));
    }
    quiet(&mut driver);

    worker.send(Input::RestartClientRepeat);
    wait(&mut driver, &|window, event| {
        window == 0 && repeated(event, "b")
    });
    worker.send(Input::SwitchFocus);
    let batch = wait(&mut driver, &|window, event| {
        window == 1 && matches!(event, UiEvent::Focus(true))
    });
    assert!(batch.iter().any(|(window, event)| {
        *window == 0
            && matches!(event, UiEvent::Key(key)
            if key.phase == KeyPhase::Up && key.synthetic && key.code == "KeyB")
    }));
    assert!(!batch.iter().any(|(window, event)| {
        *window == 0 && matches!(event, UiEvent::Focus(false))
            || *window == 1 && matches!(event, UiEvent::Key(_))
    }));
    quiet(&mut driver);

    worker.send(Input::PressOnSecondWindow);
    wait(&mut driver, &|window, event| {
        window == 1 && repeated(event, "b")
    });
    worker.send(Input::RemoveKeyboard);
    let batch = wait(&mut driver, &|window, event| {
        window == 1 && matches!(event, UiEvent::Focus(false))
    });
    assert!(batch.iter().any(|(window, event)| {
        *window == 1
            && matches!(event, UiEvent::Key(key)
            if key.phase == KeyPhase::Up && key.synthetic && key.code == "KeyB")
    }));
    quiet(&mut driver);

    worker.finish();
}

#[test]
fn hot_added_seat_supports_compositor_repeat_and_fractional_wheel_notches() {
    let (mut driver, worker) = spawn_compositor(move |mut display, mut dh, server, commands| {
        advertise(&dh);
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::with_capability(wl_seat::Capability::Keyboard);
        let mut seat = None;
        let mut initialized = 0;
        let mut wheel_initialized = 0;
        loop {
            display.dispatch_clients(&mut state).unwrap();
            if state.keyboards.len() > initialized
                && let Some(surface) = state.toplevels.first()
            {
                let keyboard = state.keyboards.last().unwrap();
                assert_eq!(keyboard.version(), 10);
                focus_keyboards(std::slice::from_ref(keyboard), surface, 0, 0);
                keyboard.key(2, 2, 30, Pressed); // A
                keyboard.key(3, 3, 30, Repeated);
                state
                    .seats
                    .last()
                    .unwrap()
                    .capabilities(wl_seat::Capability::Keyboard | wl_seat::Capability::Pointer);
                initialized += 1;
            }
            if wheel_initialized < initialized
                && let (Some(pointer), Some(surface)) =
                    (state.pointer.as_ref(), state.toplevels.first())
            {
                assert_eq!(pointer.version(), 10);
                pointer.enter(4, surface, 10., 10.);
                pointer.frame();
                pointer.axis_source(wl_pointer::AxisSource::Wheel);
                pointer.axis_value120(wl_pointer::Axis::VerticalScroll, 60);
                pointer.axis(4, wl_pointer::Axis::VerticalScroll, 10.);
                pointer.frame();
                wheel_initialized += 1;
            }
            match commands.recv_timeout(Duration::from_millis(1)) {
                Ok(true) => {
                    seat = Some(dh.create_global::<SeatServer, WlSeat, _>(10, ()));
                }
                Ok(false) => {
                    state.pointer = None;
                    dh.remove_global::<SeatServer>(seat.take().unwrap());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            display.flush_clients().unwrap();
        }
    });

    let key = open_test_window(&mut driver);
    driver.sync_outputs().unwrap();
    assert!(driver.state.devices.is_empty());

    let wait_for =
        |driver: &mut WaylandLoop, expected_seat, predicate: &dyn Fn(&UiEvent) -> bool| {
            driver.wait_until(format_args!("event from seat {expected_seat}"), |driver| {
                driver
                    .drain_events(key)
                    .any(|item| item.seat == expected_seat && predicate(&item.event))
            });
        };
    for id in 0..2 {
        worker.send(true);
        let (mut repeated, mut wheel) = (false, false);
        driver.wait_until(format_args!("input from seat {id}"), |driver| {
            for packet in driver.drain_events(key).filter(|p| p.seat == id) {
                repeated |=
                    matches!(&packet.event, UiEvent::Key(key) if key.repeat && key.key == "a");
                if let UiEvent::Wheel(event) = packet.event {
                    assert_eq!(event.delta_mode, plico_renderer::WheelDeltaMode::Line);
                    assert_eq!(event.delta_y, plico_renderer::WHEEL_LINE_DELTA / 2.);
                    wheel = true;
                }
            }
            repeated && wheel
        });
        assert!(driver.keyboard_focused(key, Some(id)));
        assert!(driver.state.next_key_repeat().is_none());
        worker.send(false);
        wait_for(&mut driver, id, &|event| {
            matches!(event, UiEvent::Focus(false))
        });
        assert!(driver.state.devices.is_empty());
        assert!(driver.state.next_key_repeat().is_none());
        assert!(!driver.keyboard_focused(key, None));
    }
    worker.finish();
}
