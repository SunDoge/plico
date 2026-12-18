use super::*;
use plico_platform::window::WindowBackground;
use wayland_protocols::ext::background_effect::v1::server::{
    ext_background_effect_manager_v1::{
        Capability, ExtBackgroundEffectManagerV1, Request as ManagerRequest,
    },
    ext_background_effect_surface_v1::{ExtBackgroundEffectSurfaceV1, Request as EffectRequest},
};

pub(super) type Manager = ExtBackgroundEffectManagerV1;

impl GlobalDispatch<Manager, ()> for SeatServer {
    fn bind(
        state: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        id: New<Manager>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        let manager = init.init(id, ());
        manager.capabilities(Capability::empty());
        state.blur_manager = Some(manager);
    }
}

requests!(Manager, |state, request, init| {
    if let ManagerRequest::GetBackgroundEffect { id, .. } = request {
        init.init(id, ());
        state.blur_events.as_ref().unwrap().send("create").unwrap();
    }
});

requests!(ExtBackgroundEffectSurfaceV1, |state, request, _init| {
    let event = match request {
        EffectRequest::SetBlurRegion { region: Some(_) } => "region",
        EffectRequest::Destroy => "destroy",
        _ => return,
    };
    state.blur_events.as_ref().unwrap().send(event).unwrap();
});

#[test]
fn standard_blur_follows_compositor_capabilities_for_existing_windows() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (update, capabilities) = mpsc::channel();
    let (requests, observed) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut handle = display.handle();
        advertise(&handle);
        handle.create_global::<SeatServer, Manager, _>(1, ());
        handle.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            blur_events: Some(requests),
            ..Default::default()
        };
        let mut configured = false;
        loop {
            display.dispatch_clients(&mut state).unwrap();
            if !configured
                && let (Some(surface), Some(toplevel)) = (&state.xdg_surface, &state.xdg_toplevel)
            {
                toplevel.configure(800, 600, Vec::new());
                surface.configure(1);
                configured = true;
            }
            display.flush_clients().unwrap();
            match capabilities.recv_timeout(Duration::from_millis(1)) {
                Ok(flags) => state.blur_manager.as_ref().unwrap().capabilities(flags),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver
        .open(
            key,
            WindowOptions::new().background(WindowBackground::Blurred),
        )
        .unwrap();
    driver.sync_outputs().unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    while !driver.state.windows[&key].configured && Instant::now() < until {
        driver.dispatch(Some(Duration::from_millis(25))).unwrap();
    }
    assert!(driver.state.windows[&key].configured);
    assert!(observed.try_recv().is_err());
    assert!(driver.state.windows[&key].blur.is_none());

    for (flags, effect, expected) in [
        (Capability::Blur, true, "create"),
        (Capability::empty(), false, "destroy"),
        (Capability::Blur, true, "create"),
    ] {
        update.send(flags).unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        while driver.state.windows[&key].blur.is_some() != effect && Instant::now() < until {
            driver.dispatch(Some(Duration::from_millis(25))).unwrap();
        }
        assert_eq!(driver.state.windows[&key].blur.is_some(), effect);
        driver.sync_outputs().unwrap();
        assert_eq!(observed.try_recv().unwrap(), expected);
        if effect {
            assert_eq!(observed.try_recv().unwrap(), "region");
        }
        assert!(observed.try_recv().is_err());
    }
    drop(update);
    worker.join().unwrap();
}
