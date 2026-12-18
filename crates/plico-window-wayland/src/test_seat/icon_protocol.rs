use super::*;
use plico_renderer::WindowIcon;
use wayland_protocols::xdg::toplevel_icon::v1::server::{
    xdg_toplevel_icon_manager_v1::{self as manager, XdgToplevelIconManagerV1 as Manager},
    xdg_toplevel_icon_v1::{self as icon, XdgToplevelIconV1 as Icon},
};
use wayland_server::{WEnum, backend::ObjectId, protocol::wl_shm::Format};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Event {
    Buffer(ObjectId, i32, i32, i32, WEnum<Format>),
    Name(String),
    AddBuffer(ObjectId, i32),
    SetIcon,
    DestroyIcon,
    DestroyBuffer,
    Commit,
}

impl SeatServer {
    pub(super) fn icon_event(&self, event: Event) {
        if let Some(observed) = &self.icon_events {
            observed.send(event).unwrap();
        }
    }
}

globals!(advertise_icons; Manager => 1);
requests!(Manager, |state, req, init| {
    match req {
        manager::Request::CreateIcon { id } => {
            init.init(id, ());
        }
        manager::Request::SetIcon { icon: Some(_), .. } => state.icon_event(Event::SetIcon),
        _ => {}
    }
});
requests!(Icon, |state, req, _init| {
    match req {
        icon::Request::SetName { icon_name } => state.icon_event(Event::Name(icon_name)),
        icon::Request::AddBuffer { buffer, scale } => {
            state.icon_event(Event::AddBuffer(buffer.id(), scale));
        }
        icon::Request::Destroy => state.icon_event(Event::DestroyIcon),
        _ => {}
    }
});

#[test]
fn window_icons_are_set_before_commit_and_reapplied_on_recreation() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (icon_events, observed) = mpsc::channel();
    let (stop, running) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut handle = display.handle();
        advertise(&handle);
        advertise_icons(&handle);
        handle.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            icon_events: Some(icon_events),
            ..Default::default()
        };
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            running.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    let mut reopen = |icon| {
        driver.remove(key);
        driver
            .open(key, WindowOptions::new().decorations(false).icon(icon))
            .unwrap();
        driver.sync_outputs().unwrap();
        observed.try_iter().collect::<Vec<_>>()
    };
    assert_eq!(
        reopen(WindowIcon::Named("plico-test".into())),
        [
            Event::Name("plico-test".into()),
            Event::SetIcon,
            Event::DestroyIcon,
            Event::Commit
        ]
    );
    assert_eq!(
        reopen(WindowIcon::Named("invalid/name".into())),
        [Event::Commit]
    );
    for _ in 0..2 {
        let events = reopen(WindowIcon::Rgba {
            size: 2,
            pixels: [255, 0, 0, 128].repeat(4),
        });
        assert!(
            matches!(
                &events[..],
                [
                    Event::Buffer(id, 2, 2, 8, WEnum::Value(Format::Argb8888)),
                    Event::AddBuffer(added, 1),
                    Event::SetIcon,
                    Event::DestroyIcon,
                    Event::DestroyBuffer,
                    Event::Commit,
                ] if id == added
            ),
            "{events:?}"
        );
    }
    drop(stop);
    worker.join().unwrap();
}
