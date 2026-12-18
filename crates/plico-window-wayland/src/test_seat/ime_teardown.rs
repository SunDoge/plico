use super::*;
use plico_renderer::{ImeEvent, ImeState, WidgetImePurpose};
use plico_window::{InputStamp, WindowEvent};
use wayland_protocols::wp::text_input::zv3::server::{
    zwp_text_input_manager_v3::{Request as ManagerRequest, ZwpTextInputManagerV3 as Manager},
    zwp_text_input_v3::{Request, ZwpTextInputV3 as Input},
};

#[derive(Default)]
pub(super) struct Probe {
    input: Option<Input>,
    enabled: bool,
    serial: u32,
}

globals!(advertise_ime; Manager => 1);
requests!(Manager, |state, request, init| {
    if let ManagerRequest::GetTextInput { id, .. } = request {
        state.ime_probe.input = Some(init.init(id, ()));
    }
});
requests!(Input, |state, request, _init| {
    let probe = &mut state.ime_probe;
    match request {
        Request::Enable => probe.enabled = true,
        Request::Disable => probe.enabled = false,
        Request::Commit => {
            probe.serial += 1;
            let input = probe.input.as_ref().unwrap();
            match probe.serial {
                1 => {
                    assert!(probe.enabled);
                    input.preedit_string(Some("unfinished".into()), 10, 10);
                    input.done(1);
                    input.commit_string(Some("old surface".into()));
                    input.done(1);
                }
                2 => assert!(!probe.enabled),
                3 => {
                    assert!(probe.enabled);
                    input.commit_string(Some("late edit".into()));
                    input.done(1);
                    input.commit_string(Some("new surface".into()));
                    input.done(3);
                }
                _ => panic!("unexpected text-input commit"),
            }
        }
        _ => {}
    }
});

#[test]
fn text_input_disables_on_surface_removal_and_rejects_old_edits_after_reopen() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        advertise_ime(&dh);
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            keyboard_only: true,
            ..Default::default()
        };
        let mut entered = 0;
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if let Some(input) = &state.ime_probe.input
                && let Some(surface) = state.toplevels.get(entered)
            {
                input.enter(surface);
                entered += 1;
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    let open_editor = |driver: &mut WaylandLoop, client_id| {
        driver.open(key, WindowOptions::new()).unwrap();
        dispatch_until(driver, |driver| {
            driver
                .state
                .devices
                .iter()
                .any(|d| d.ime_target == Some(key))
        });
        let state = &mut driver.state;
        let seat = &mut state.devices[0];
        let window = state.windows.get_mut(&key).unwrap();
        seat.ime.sync(
            Some(ImeState {
                client_id,
                cursor_area: [0., 0., 1., 20.],
                surrounding_text: String::new(),
                surrounding_cursor: 0,
                surrounding_anchor: 0,
                selection_utf16: 0..0,
                selection_reversed: false,
                marked_range_utf16: None,
                purpose: WidgetImePurpose::Normal,
                multiline: false,
                completion: false,
                spellcheck: false,
            }),
            &mut window.input_from(seat.id),
        );
    };
    let has_commit = |driver: &WaylandLoop, expected: &str| {
        driver.state.windows[&key].events.0.iter().any(|packet| {
            matches!(&packet.event, UiEvent::Ime(ImeEvent::Commit(text)) if text == expected)
        })
    };
    open_editor(&mut driver, 1);
    dispatch_until(&mut driver, |driver| has_commit(driver, "old surface"));
    assert!(driver.state.windows[&key].events.0.iter().any(|packet| {
        matches!(&packet.event, UiEvent::Ime(ImeEvent::Preedit { text, .. }) if text == "unfinished")
    }));
    let events = driver.remove(key);
    assert!(matches!(
        events.0.as_slice(),
        [WindowEvent {
            event: UiEvent::Ime(ImeEvent::Disabled),
            stamp: InputStamp::ImeDisabled(1),
            ..
        }]
    ));
    open_editor(&mut driver, 2);
    dispatch_until(&mut driver, |driver| has_commit(driver, "new surface"));
    assert!(!has_commit(&driver, "late edit"));
    drop(stop);
    worker.join().unwrap();
}

fn dispatch_until(driver: &mut WaylandLoop, ready: impl Fn(&WaylandLoop) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !ready(driver) {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for text input"
        );
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
    }
}
