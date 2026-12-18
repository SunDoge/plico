use super::*;

pub(super) fn exercise_mouse() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut handle = display.handle();
        advertise(&handle);
        handle.create_global::<SeatServer, WlSeat, _>(5, ());
        handle.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            pointer_only: true,
            ..Default::default()
        };
        let mut entered = false;
        let mut left = false;
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if let (Some(surface), Some(pointer)) = (state.toplevels.first(), &state.pointer) {
                if !entered {
                    pointer.enter(31, surface, 10., 12.);
                    pointer.frame();
                    entered = true;
                }
                if !left && state.cursor_buffers.len() >= 2 {
                    pointer.leave(33, surface);
                    pointer.frame();
                    left = true;
                }
            }
            display.flush_clients().unwrap();
        }
        state.cursor_buffers
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        driver.dispatch(Some(Duration::from_millis(50))).unwrap();
        if driver
            .state
            .devices
            .first()
            .is_some_and(|seat| seat.pointer_target == Some(key))
        {
            break;
        }
        assert!(Instant::now() < deadline, "pointer never entered");
    }
    driver.state.devices[0].input.update_cursor(
        &driver.conn,
        plico::CursorStyle::Wait,
        &driver.state.shm,
    );
    assert!(driver.state.devices[0].input.cursor_deadline().is_some());
    while driver.state.devices[0].pointer_target.is_some() {
        driver.dispatch(Some(Duration::from_millis(150))).unwrap();
        assert!(
            Instant::now() < deadline,
            "stationary cursor did not advance"
        );
    }
    assert!(driver.state.devices[0].input.cursor_deadline().is_none());
    driver.dispatch(Some(Duration::from_millis(130))).unwrap();
    driver.sync_outputs().unwrap();
    drop(stop);
    let frames = worker.join().unwrap();
    assert_eq!(frames.len(), 2);
    assert_ne!(frames[0], frames[1]);
}
