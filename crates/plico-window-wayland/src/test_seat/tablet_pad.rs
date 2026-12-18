use super::*;
use plico_renderer::{
    FrameSource, GesturePhase::*, TabletPadControl, TabletPadControl::*, TabletPadEvent,
};
use wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_pad_dial_v2::ZwpTabletPadDialV2 as ServerDial,
    zwp_tablet_pad_group_v2::ZwpTabletPadGroupV2 as Group,
    zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2 as ServerRing,
    zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2 as ServerStrip,
    zwp_tablet_pad_v2::{ButtonState, ZwpTabletPadV2 as Pad},
};

requests!(Pad, Group, ServerRing, ServerStrip, ServerDial);

#[derive(Default)]
struct PadView {
    controls: Vec<TabletPadControl>,
}

impl plico_tree::TreeView for PadView {
    fn show(&mut self, _: &mut plico_tree::Ui<'_>) {}

    fn on_tablet_pad(&mut self, event: TabletPadEvent) -> bool {
        self.controls.push(event.control);
        true
    }
}

#[test]
fn tablet_pad_controls_follow_focus_and_cancel_on_removal() {
    run_pad_focus_test(false);
}

#[test]
fn removing_a_window_returns_tablet_pad_cancellation_to_the_retained_view() {
    run_pad_focus_test(true);
}

fn run_pad_focus_test(remove_surface: bool) {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise_compositor(&dh);
        advertise_shell(&dh);
        dh.create_global::<SeatServer, Manager, _>(2, ());
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        let client = dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        let mut sent = false;
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if !sent
                && let (Some(seat), [first, second]) = (&state.tablet, state.toplevels.as_slice())
            {
                assert_eq!(seat.version(), 2);
                let tablet = add_tablet(&client, &dh, seat);
                let pad = client
                    .create_resource::<Pad, _, SeatServer>(&dh, 2, ())
                    .unwrap();
                let group = client
                    .create_resource::<Group, _, SeatServer>(&dh, 2, ())
                    .unwrap();
                let ring = client
                    .create_resource::<ServerRing, _, SeatServer>(&dh, 2, ())
                    .unwrap();
                let strip = client
                    .create_resource::<ServerStrip, _, SeatServer>(&dh, 2, ())
                    .unwrap();
                let dial = client
                    .create_resource::<ServerDial, _, SeatServer>(&dh, 2, ())
                    .unwrap();
                seat.pad_added(&pad);
                pad.group(&group);
                group.ring(&ring);
                group.strip(&strip);
                group.dial(&dial);
                group.modes(2);
                group.done();
                pad.buttons(4);
                pad.done();
                pad.enter(1, &tablet, first);
                group.mode_switch(1, 2, 1);
                pad.button(3, 2, ButtonState::Pressed);
                ring.angle(35.);
                ring.angle(45.);
                ring.frame(4);
                strip.position(65535);
                strip.frame(4);
                strip.stop();
                strip.frame(5);
                dial.delta(120);
                dial.delta(-30);
                dial.frame(5);
                pad.button(6, 2, ButtonState::Released);
                ring.angle(180.);
                // Pending sample belongs to the old focus and must be discarded.
                pad.leave(7, first);
                pad.enter(8, &tablet, second);
                group.mode_switch(8, 9, 0);
                ring.frame(10);
                strip.position(0);
                strip.frame(11);
                if !remove_surface {
                    pad.removed();
                }
                sent = true;
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let keys = [0, 1].map(plico_renderer::platform::initial_window_resource_key);
    for key in keys {
        driver.open(key, WindowOptions::new()).unwrap();
    }
    let mut sources = keys.map(|_| plico_tree::TreeSource::new(PadView::default()));
    let until = Instant::now() + Duration::from_secs(2);
    let end = if remove_surface {
        Strip {
            index: 0,
            phase: Started,
            position: Some(0.),
        }
    } else {
        Focus(false)
    };
    while Instant::now() < until && sources[1].view().controls.last() != Some(&end) {
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
        for (i, key) in keys.into_iter().enumerate() {
            for packet in driver.events(key).unwrap().0.drain(..) {
                if let UiEvent::TabletPad(event) = packet.event {
                    assert_eq!(packet.seat, 0);
                    assert_eq!(event.device, 0);
                    assert!(sources[i].handle_event(packet.event).request_redraw);
                }
            }
        }
    }
    if remove_surface {
        let second = keys[1];
        driver
            .events(second)
            .unwrap()
            .push(UiEvent::TabletPad(TabletPadEvent {
                device: 0,
                control: Button {
                    index: 1,
                    pressed: true,
                },
            }));
        for packet in driver.remove(second).0 {
            assert_eq!(packet.seat, 0);
            assert!(sources[1].handle_event(packet.event).request_redraw);
        }
        assert!(driver.remove(second).0.is_empty());
        driver.open(second, WindowOptions::new()).unwrap();
        assert!(driver.events(second).unwrap().0.is_empty());
    }
    drop(stop);
    worker.join().unwrap();
    let received = sources.each_ref().map(|source| &source.view().controls);
    assert_eq!(
        received[0].as_slice(),
        [
            Focus(true),
            Mode { group: 0, mode: 1 },
            Button {
                index: 2,
                pressed: true
            },
            Ring {
                index: 0,
                phase: Started,
                degrees: Some(45.)
            },
            Strip {
                index: 0,
                phase: Started,
                position: Some(1.)
            },
            Strip {
                index: 0,
                phase: Ended,
                position: None
            },
            Dial {
                index: 0,
                detents: 0.75
            },
            Button {
                index: 2,
                pressed: false
            },
            Ring {
                index: 0,
                phase: Cancelled,
                degrees: None
            },
            Focus(false),
        ]
    );
    assert_eq!(
        received[1].as_slice(),
        [
            Focus(true),
            Mode { group: 0, mode: 0 },
            Strip {
                index: 0,
                phase: Started,
                position: Some(0.)
            },
            Strip {
                index: 0,
                phase: Cancelled,
                position: None
            },
            Focus(false),
        ]
    );
}
