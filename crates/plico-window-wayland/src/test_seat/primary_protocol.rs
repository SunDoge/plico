use super::*;
use plico_renderer::{KeyEvent, KeyPhase};
use wayland_protocols::wp::primary_selection::zv1::server::{
    zwp_primary_selection_device_manager_v1::{
        self as manager, ZwpPrimarySelectionDeviceManagerV1 as Manager,
    },
    zwp_primary_selection_device_v1::{self as device, ZwpPrimarySelectionDeviceV1 as Device},
    zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1 as Source,
};

globals!(advertise_primary; Manager => 1);
requests!(Source);
requests!(Manager, |state, req, init| {
    match req {
        manager::Request::CreateSource { id } => {
            init.init(id, ());
        }
        manager::Request::GetDevice { id, seat } => {
            let seat = state
                .seats
                .iter()
                .position(|candidate| *candidate == seat)
                .unwrap();
            init.init(id, seat);
        }
        _ => {}
    }
});

impl Dispatch<Device, usize> for SeatServer {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &Device,
        request: device::Request,
        seat: &usize,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let device::Request::SetSelection {
            source: Some(_),
            serial,
        } = request
        {
            assert_eq!(serial, 31 + *seat as u32);
            state.primary_selections.push(*seat);
        }
    }
}

#[derive(Default)]
struct Editor(String);

impl FrameSource for Editor {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::TRANSPARENT
    }

    fn handle_event(&mut self, event: UiEvent) -> plico_renderer::platform::EventResponse {
        if let UiEvent::Key(key) = event {
            self.0 = key.key;
        }
        Default::default()
    }

    fn primary_selection(&self) -> Option<(u64, String)> {
        Some((1, self.0.clone()))
    }
}

impl Host for Editor {
    fn source(&mut self) -> &mut dyn FrameSource {
        self
    }

    fn exiting(&self) -> bool {
        true
    }
}

#[test]
fn multiple_seats_publish_primary_from_the_same_input_batch() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut handle = display.handle();
        advertise(&handle);
        advertise_primary(&handle);
        for _ in 0..2 {
            handle.create_global::<SeatServer, WlSeat, _>(5, ());
        }
        handle.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            keyboard_only: true,
            ..Default::default()
        };
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            display.flush_clients().unwrap();
        }
        state.primary_selections
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver
        .open(key, WindowOptions::new().decorations(false))
        .unwrap();
    driver.sync_outputs().unwrap();
    let state = &mut driver.state;
    for (i, seat) in state.devices.iter_mut().enumerate() {
        seat.keyboard_enter(&mut state.windows, Some(key), 31 + i as u32);
    }
    let window = state.windows.get_mut(&key).unwrap();
    window.configured = true;
    for (seat, text) in [(0, "first"), (1, "second")] {
        window.input_from(seat).push(UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            text,
            plico::Modifiers::empty(),
        )));
    }
    driver.tick(key, &mut Editor::default()).unwrap();
    driver.sync_outputs().unwrap();
    drop(stop);

    assert_eq!(worker.join().unwrap(), [0, 1]);
}
