use super::*;
use plico_renderer::TouchGeometry;

#[test]
fn touch_geometry_tracks_the_contact_across_frames_and_id_reuse() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut handle = display.handle();
        advertise(&handle);
        handle.create_global::<SeatServer, WlSeat, _>(6, ());
        handle.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        let mut sent = false;
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if !sent
                && let (Some(surface), Some(touch)) =
                    (state.toplevels.first(), state.touches.first())
            {
                touch.down(10, 10, surface, 4, 40., 20.);
                touch.orientation(4, -15.);
                touch.shape(4, 11.5, 6.);
                touch.down(11, 11, surface, 5, 70., 20.);
                touch.frame();

                touch.motion(12, 4, 41., 20.);
                touch.shape(4, 12., 7.);
                touch.frame();

                // No motion: the contact still gets a single geometry update.
                touch.orientation(4, 25.);
                touch.shape(4, 14., 8.);
                touch.frame();

                // Another finger is still down, so up and reuse stay in one frame.
                touch.up(13, 13, 4);
                touch.down(14, 14, surface, 4, 43., 20.);
                touch.orientation(4, 0.);
                touch.frame();
                touch.cancel();
                sent = true;
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut seen = Vec::new();
    while seen.len() < 8 {
        driver.dispatch(Some(Duration::from_millis(10))).unwrap();
        seen.extend(
            driver
                .events(key)
                .unwrap()
                .0
                .drain(..)
                .filter_map(|packet| {
                    if let UiEvent::Pointer(event) = packet.event {
                        Some((
                            event.phase,
                            event.properties.id.lo,
                            event.position.x,
                            event.properties.touch_geometry,
                        ))
                    } else {
                        None
                    }
                }),
        );
        assert!(Instant::now() < deadline, "missing touch events: {seen:?}");
    }
    let geometry = |diameters, orientation| TouchGeometry {
        diameters,
        orientation,
    };
    let empty = TouchGeometry::default();
    let changed = geometry(Some([14., 8.]), Some(25.));
    let reused = geometry(None, Some(0.));
    use PointerPhase::*;
    assert_eq!(
        &seen[..6],
        &[
            (Down, 4, 40., geometry(Some([11.5, 6.]), Some(-15.))),
            (Down, 5, 70., empty),
            (Move, 4, 41., geometry(Some([12., 7.]), Some(-15.))),
            (Move, 4, 41., changed),
            (Up, 4, 41., changed),
            (Down, 4, 43., reused),
        ]
    );
    assert!(seen[6..].contains(&(Cancel, 4, 43., reused)));
    assert!(seen[6..].contains(&(Cancel, 5, 70., empty)));
    drop(stop);
    worker.join().unwrap();
}
