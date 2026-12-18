use super::*;

enum Event {
    Configure { suspended: bool, serial: u32 },
    Complete(usize),
}

#[test]
fn resume_releases_the_old_frame_and_only_the_new_callback_unblocks_rendering() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (send, events) = mpsc::channel();
    let (sent, receive) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut handle = display.handle();
        advertise_compositor(&handle);
        handle.create_global::<SeatServer, WlShm, _>(1, ());
        handle.create_global::<SeatServer, XdgWmBase, _>(6, ());
        handle.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        loop {
            display.dispatch_clients(&mut state).unwrap();
            display.flush_clients().unwrap();
            match events.recv_timeout(Duration::from_millis(1)) {
                Ok(Event::Configure { suspended, serial }) => {
                    let states = if suspended {
                        u32::from(xdg_toplevel::State::Suspended)
                            .to_ne_bytes()
                            .to_vec()
                    } else {
                        Vec::new()
                    };
                    state
                        .xdg_toplevel
                        .as_ref()
                        .unwrap()
                        .configure(300, 200, states);
                    state.xdg_surface.as_ref().unwrap().configure(serial);
                }
                Ok(Event::Complete(index)) => state.frame_callbacks[index].done(0),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            display.flush_clients().unwrap();
            sent.send(()).unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver
        .open(key, WindowOptions::new().decorations(false))
        .unwrap();
    driver.sync_outputs().unwrap();
    let surface = driver.state.windows[&key].surface.clone();
    let dispatch = |driver: &mut WaylandLoop, event| {
        send.send(event).unwrap();
        receive.recv_timeout(Duration::from_secs(2)).unwrap();
        driver.sync_outputs().unwrap();
    };
    dispatch(
        &mut driver,
        Event::Configure {
            suspended: false,
            serial: 1,
        },
    );
    surface.request_tick();
    driver.sync_outputs().unwrap();
    assert!(surface.frame_pending());

    dispatch(
        &mut driver,
        Event::Configure {
            suspended: true,
            serial: 2,
        },
    );
    assert!(driver.state.windows[&key].metrics.occluded);
    assert!(surface.frame_pending());

    dispatch(
        &mut driver,
        Event::Configure {
            suspended: false,
            serial: 3,
        },
    );
    assert!(!driver.state.windows[&key].metrics.occluded);
    assert!(
        !surface.frame_pending(),
        "resume waited for the old callback"
    );
    surface.request_tick();
    driver.sync_outputs().unwrap();
    dispatch(&mut driver, Event::Complete(0));
    assert!(
        surface.frame_pending(),
        "the old callback released the new frame"
    );
    dispatch(&mut driver, Event::Complete(1));
    assert!(!surface.frame_pending());

    drop(send);
    worker.join().unwrap();
}
