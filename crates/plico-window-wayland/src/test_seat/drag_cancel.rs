use super::*;
use plico_renderer::{
    DropAcceptance, DropAction, DropFormat, FrameSource, NativeDragEvent, NativeDragOutcome,
    NativeDragRequest,
    transfer::{self, Data, Item, Representation},
};
use rustix::event::{PollFd, PollFlags, Timespec};
use std::{
    os::fd::{AsFd, OwnedFd},
    sync::Mutex,
};
use wayland_server::protocol::{
    wl_data_device::{self, WlDataDevice},
    wl_data_device_manager::{self, WlDataDeviceManager},
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
};

#[derive(Default)]
pub(super) struct Probe {
    device: Option<WlDataDevice>,
    write: Option<OwnedFd>,
    outgoing_reads: Vec<OwnedFd>,
    source_removed: bool,
    offer_removed: bool,
    acknowledged: bool,
    finished_offer: Option<wayland_server::backend::ObjectId>,
    finish_move_on_eof: bool,
    move_source: Option<WlDataSource>,
}

globals!(advertise_drag_manager; WlDataDeviceManager => 3);
requests!(WlDataDeviceManager, |state, request, init| {
    match request {
        wl_data_device_manager::Request::GetDataDevice { id, .. } => {
            state.drag_probe.device = Some(init.init(id, ()));
        }
        wl_data_device_manager::Request::CreateDataSource { id } => {
            init.init(id, ());
        }
        _ => {}
    }
});
requests!(WlDataDevice, |state, request, _init| {
    if let wl_data_device::Request::StartDrag {
        source: Some(source),
        ..
    } = request
    {
        let formats: &[_] = if state.drag_probe.finish_move_on_eof {
            source.action(wl_data_device_manager::DndAction::Move);
            state.drag_probe.move_source = Some(source.clone());
            &[transfer::TEXT]
        } else {
            &[transfer::TEXT, transfer::HTML]
        };
        for &mime in formats {
            let (read, write) = rustix::pipe::pipe().unwrap();
            source.send(mime.into(), write.as_fd());
            state.drag_probe.outgoing_reads.push(read);
        }
    }
});
impl Dispatch<WlDataOffer, ()> for SeatServer {
    fn request(
        state: &mut Self,
        _: &Client,
        offer: &WlDataOffer,
        request: wl_data_offer::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_data_offer::Request::Receive { fd, .. } => state.drag_probe.write = Some(fd),
            wl_data_offer::Request::Destroy => state.drag_probe.offer_removed = true,
            wl_data_offer::Request::Finish => {
                state.drag_probe.acknowledged = true;
                state.drag_probe.finished_offer = Some(offer.id());
            }
            _ => {}
        }
    }
}
requests!(WlDataSource, |state, request, _init| {
    if matches!(request, wl_data_source::Request::Destroy) {
        state.drag_probe.source_removed = true;
    }
});

struct Empty;
impl FrameSource for Empty {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::BLACK
    }
}
impl Host for Empty {
    fn source(&mut self) -> &mut dyn FrameSource {
        self
    }
}

#[test]
fn removing_a_window_cancels_drag_sources_and_closes_both_pipe_directions() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let (streaming, stream_ready) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        advertise_drag_manager(&dh);
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        let client = dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        let mut sent = false;
        let mut report_writes = Some(streaming);
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if !sent
                && let (Some(device), Some(surface)) =
                    (&state.drag_probe.device, state.toplevels.first())
            {
                let offer = client
                    .create_resource::<WlDataOffer, _, SeatServer>(&dh, 3, ())
                    .unwrap();
                device.data_offer(&offer);
                offer.offer("text/plain".into());
                device.enter(7, surface, 20., 30., Some(&offer));
                offer.source_actions(wl_data_device_manager::DndAction::Move);
                offer.action(wl_data_device_manager::DndAction::Move);
                device.drop();
                sent = true;
            }
            display.flush_clients().unwrap();
            if let Some(read) = state.drag_probe.outgoing_reads.first()
                && pipe_events(read, PollFlags::IN).contains(PollFlags::IN)
                && let Some(report) = report_writes.take()
            {
                report.send(()).unwrap();
            }
        }
        state.drag_probe
    });

    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    let offer = loop {
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
        if let Some(offer) = driver
            .events(key)
            .unwrap()
            .0
            .drain(..)
            .find_map(|packet| match packet.event {
                UiEvent::NativeDrag(NativeDragEvent::RequestDrop(offer)) => Some(offer),
                _ => None,
            })
        {
            break offer;
        }
        assert!(Instant::now() < until, "expected incoming drop");
    };
    let state = &mut driver.state;
    let device = &mut state.devices[0];
    device.drag.respond(
        &state.handle,
        state.windows.get_mut(&key).unwrap(),
        offer.id,
        true,
        DropAcceptance {
            formats: vec![DropFormat::Text],
            actions: vec![DropAction::Move],
        },
    );
    let grab = input::Grab::new(key, &device.seat, 8, input::Origin::Mouse);
    device.input.press(grab);
    let (release_provider, provider_work) = mpsc::channel();
    let (started, provider_started) = mpsc::channel();
    let provider_work = Mutex::new(provider_work);
    let drag_data = Data::new([Item::new([
        Representation::bytes(transfer::TEXT, vec![b'x'; 8 * 1024 * 1024]).unwrap(),
        Representation::lazy(transfer::HTML, move || {
            started.send(()).unwrap();
            let _ = provider_work
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5));
            Ok(b"<p>Finished too late</p>".to_vec())
        })
        .unwrap(),
    ])
    .unwrap()]);
    drag::begin(
        Some(drag::Trigger {
            seat: 0,
            pointer: None,
            press_serial: None,
        }),
        state,
        key,
        &mut Empty,
        &driver.qh,
        NativeDragRequest {
            id: 42,
            touch: false,
            actions: [DropAction::Copy].into(),
            data: drag_data,
            image: None,
            preview: None,
        },
    );
    driver.sync_outputs().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let (mut streaming, mut rendering) = (false, false);
    while !(streaming && rendering) {
        assert!(
            Instant::now() < deadline,
            "drag source did not start both requests"
        );
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
        streaming |= stream_ready.try_recv().is_ok();
        rendering |= provider_started.try_recv().is_ok();
    }
    let terminal = driver
        .remove(key)
        .0
        .into_iter()
        .map(|packet| packet.event)
        .collect::<Vec<_>>();
    assert_eq!(
        terminal,
        [
            UiEvent::NativeDrag(NativeDragEvent::Drop {
                id: offer.id,
                drop: None,
            }),
            UiEvent::NativeDrag(NativeDragEvent::Finished {
                id: 42,
                outcome: NativeDragOutcome::Canceled
            }),
        ]
    );
    driver.open(key, WindowOptions::new()).unwrap();
    driver.sync_outputs().unwrap();
    assert!(
        !driver
            .events(key)
            .unwrap()
            .0
            .iter()
            .any(|packet| matches!(packet.event, UiEvent::NativeDrag(_)))
    );
    drop(stop);
    let probe = worker.join().unwrap();
    assert!(probe.offer_removed);
    assert!(probe.source_removed);
    assert!(!probe.acknowledged);
    let write = probe.write.expect("peer received a pipe");
    assert!(pipe_events(&write, PollFlags::OUT).contains(PollFlags::ERR));
    let [in_flight, waiting_for_provider] = probe.outgoing_reads.as_slice() else {
        panic!("expected both outgoing pipes")
    };
    assert!(pipe_events(in_flight, PollFlags::IN).contains(PollFlags::IN | PollFlags::HUP));
    assert_eq!(
        pipe_events(waiting_for_provider, PollFlags::IN),
        PollFlags::HUP
    );
    release_provider.send(()).unwrap();
}

fn pipe_events(fd: &OwnedFd, interest: PollFlags) -> PollFlags {
    let mut descriptors = [PollFd::new(fd, interest)];
    rustix::event::poll(
        &mut descriptors,
        Some(&Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        }),
    )
    .unwrap();
    descriptors[0].revents()
}

#[test]
fn outgoing_move_requires_successful_payload_transfer() {
    for fail in [false, true] {
        let (server, socket) = UnixStream::pair().unwrap();
        let (stop, shutdown) = mpsc::channel::<()>();
        let worker = thread::spawn(move || {
            let mut display = Display::<SeatServer>::new().unwrap();
            let mut handle = display.handle();
            advertise(&handle);
            advertise_drag_manager(&handle);
            handle.create_global::<SeatServer, WlSeat, _>(5, ());
            handle.insert_client(server, Arc::new(())).unwrap();
            let mut state = SeatServer::default();
            state.drag_probe.finish_move_on_eof = true;
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                shutdown.recv_timeout(Duration::from_millis(1))
            {
                display.dispatch_clients(&mut state).unwrap();
                let probe = &mut state.drag_probe;
                if let Some(read) = probe.outgoing_reads.first()
                    && pipe_events(read, PollFlags::IN).contains(PollFlags::HUP)
                    && let Some(source) = probe.move_source.take()
                {
                    let readable = pipe_events(read, PollFlags::IN).contains(PollFlags::IN);
                    assert_eq!(readable, !fail);
                    source.dnd_drop_performed();
                    source.dnd_finished();
                }
                display.flush_clients().unwrap();
            }
        });
        let mut driver =
            WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
        let key = plico_renderer::platform::initial_window_resource_key(0);
        driver.open(key, WindowOptions::new()).unwrap();
        driver.sync_outputs().unwrap();
        let state = &mut driver.state;
        let device = &mut state.devices[0];
        device
            .input
            .press(input::Grab::new(key, &device.seat, 8, input::Origin::Mouse));
        let text = Representation::lazy(transfer::TEXT, move || {
            if fail {
                Err(transfer::Error::Unavailable)
            } else {
                Ok(b"moved content".to_vec())
            }
        })
        .unwrap();
        drag::begin(
            Some(drag::Trigger {
                seat: 0,
                pointer: None,
                press_serial: None,
            }),
            state,
            key,
            &mut Empty,
            &driver.qh,
            NativeDragRequest {
                id: 42,
                touch: false,
                actions: [DropAction::Move].into(),
                data: Data::new([Item::new([text]).unwrap()]),
                image: None,
                preview: None,
            },
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        let outcome = loop {
            driver.dispatch(Some(Duration::from_millis(20))).unwrap();
            if let Some(outcome) =
                driver
                    .events(key)
                    .unwrap()
                    .0
                    .drain(..)
                    .find_map(|packet| match packet.event {
                        UiEvent::NativeDrag(NativeDragEvent::Finished { id: 42, outcome }) => {
                            Some(outcome)
                        }
                        _ => None,
                    })
            {
                break outcome;
            }
            assert!(Instant::now() < deadline, "no finished event");
        };
        if fail {
            assert!(
                matches!(outcome, NativeDragOutcome::Failed(_)),
                "{outcome:?}"
            );
        } else {
            assert_eq!(outcome, NativeDragOutcome::Dropped(Some(DropAction::Move)));
        }
        drop(stop);
        worker.join().unwrap();
    }
}

#[test]
fn new_drag_does_not_destroy_a_drop_waiting_to_be_read() {
    use std::io::Write;
    const LATIN1: &str = "text/PLAIN; charset=\"ISO-8859-1\"";

    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut handle = display.handle();
        advertise(&handle);
        advertise_drag_manager(&handle);
        handle.create_global::<SeatServer, WlSeat, _>(5, ());
        let client = handle.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        let mut first = None;
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if first.is_none()
                && let (Some(device), Some(surface)) =
                    (&state.drag_probe.device, state.toplevels.first())
            {
                for serial in [7, 12] {
                    let offer = client
                        .create_resource::<WlDataOffer, _, SeatServer>(&handle, 3, ())
                        .unwrap();
                    device.data_offer(&offer);
                    offer.offer(LATIN1.into());
                    device.enter(serial, surface, 20., 30., Some(&offer));
                    use wl_data_device_manager::DndAction;
                    offer.source_actions(DndAction::Copy | DndAction::Move);
                    if serial == 12 {
                        // A modifier can change the drop action without motion.
                        offer.action(DndAction::Copy);
                    }
                    offer.action(DndAction::Move);
                    offer.action(DndAction::Move);
                    if serial == 7 {
                        first = Some(offer.id());
                        device.drop();
                        device.leave();
                    }
                }
            }
            if let Some(write) = state.drag_probe.write.take() {
                std::fs::File::from(write).write_all(b"caf\xe9").unwrap();
            }
            display.flush_clients().unwrap();
        }
        (first, state.drag_probe.finished_offer)
    });

    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut first_drop = None;
    let mut second_hover = Vec::new();
    while second_hover.len() < 3 || first_drop.is_none() {
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
        for packet in driver.events(key).unwrap().0.drain(..) {
            match packet.event {
                UiEvent::NativeDrag(NativeDragEvent::RequestDrop(offer)) => {
                    first_drop = Some(offer.id)
                }
                UiEvent::NativeDrag(NativeDragEvent::Hover(offer)) if offer.id == 12 => {
                    assert_eq!(offer.position, Some([20., 30.]));
                    second_hover.push(offer.proposed_action);
                }
                _ => {}
            }
        }
        assert!(Instant::now() < deadline, "expected two offers");
    }
    let id = first_drop.unwrap();
    assert_eq!(id, 7);
    assert_eq!(
        second_hover,
        [None, Some(DropAction::Copy), Some(DropAction::Move)]
    );
    let state = &mut driver.state;
    state.devices[0].drag.respond(
        &state.handle,
        state.windows.get_mut(&key).unwrap(),
        id,
        true,
        DropAcceptance {
            formats: vec![DropFormat::Text],
            actions: vec![DropAction::Move],
        },
    );

    let received = loop {
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
        if let Some(drop) = driver
            .events(key)
            .unwrap()
            .0
            .drain(..)
            .find_map(|packet| match packet.event {
                UiEvent::NativeDrag(NativeDragEvent::Drop { id: 7, drop }) => Some(drop),
                _ => None,
            })
        {
            break drop.expect("the first offer must survive until transfer completes");
        }
        assert!(Instant::now() < deadline, "the first drop never arrived");
    };
    assert_eq!(received.action, Some(DropAction::Move));
    assert_eq!(
        received.data,
        [plico_renderer::DropData::Text("café".into())]
    );
    driver.state.devices[0].drag.acknowledge(key, id, true);
    driver.sync_outputs().unwrap();
    drop(stop);
    let (first, finished) = worker.join().unwrap();
    assert!(first.is_some());
    assert_eq!(first, finished);
}
