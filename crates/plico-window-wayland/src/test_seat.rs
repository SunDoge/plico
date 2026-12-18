//! A private compositor for input events unavailable through Fakeland's injector.
//! No GPU, desktop session, input device or process-wide environment changes.
use super::*;
use plico_renderer::{PointerButton, PointerPhase, PointerType};
use std::{os::unix::net::UnixStream, sync::mpsc, thread};
use wayland_protocols::{
    wp::cursor_shape::v1::server::{
        wp_cursor_shape_device_v1::{self as shape, WpCursorShapeDeviceV1 as ShapeDevice},
        wp_cursor_shape_manager_v1::{
            self as shape_manager, WpCursorShapeManagerV1 as ShapeManager,
        },
    },
    wp::pointer_gestures::zv1::server::{
        zwp_pointer_gesture_hold_v1::ZwpPointerGestureHoldV1 as Hold,
        zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1 as Pinch,
        zwp_pointer_gesture_swipe_v1::ZwpPointerGestureSwipeV1 as Swipe,
        zwp_pointer_gestures_v1::{self as gestures, ZwpPointerGesturesV1 as GestureManager},
    },
    wp::tablet::zv2::server::{
        zwp_tablet_manager_v2::{self as manager, ZwpTabletManagerV2 as Manager},
        zwp_tablet_seat_v2::ZwpTabletSeatV2 as TabletSeat,
        zwp_tablet_tool_v2::{self as tablet_tool, ButtonState, ZwpTabletToolV2 as Tool},
        zwp_tablet_v2::ZwpTabletV2 as Device,
    },
    xdg::activation::v1::server::{
        xdg_activation_token_v1::{self, XdgActivationTokenV1},
        xdg_activation_v1::{self, XdgActivationV1},
    },
    xdg::shell::server::{
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::{self, XdgToplevel},
        xdg_wm_base::{self, XdgWmBase},
    },
};
use wayland_server::{
    Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, New, Resource,
    protocol::{
        wl_buffer::WlBuffer,
        wl_callback::WlCallback,
        wl_compositor::{self, WlCompositor},
        wl_keyboard::{self, WlKeyboard},
        wl_output::{self, WlOutput},
        wl_pointer::{self, WlPointer},
        wl_region::WlRegion,
        wl_seat::{self, WlSeat},
        wl_shm::{self, WlShm},
        wl_shm_pool::{self, WlShmPool},
        wl_subcompositor::{self, WlSubcompositor},
        wl_subsurface::WlSubsurface,
        wl_surface::{self, WlSurface},
        wl_touch::WlTouch,
    },
};

#[derive(Default)]
struct SeatServer {
    seats: Vec<WlSeat>,
    keyboards: Vec<WlKeyboard>,
    toplevels: Vec<WlSurface>,
    xdg_surface: Option<XdgSurface>,
    xdg_toplevel: Option<XdgToplevel>,
    keyboard_only: bool,
    pointer_only: bool,
    pointer: Option<WlPointer>,
    hold: Option<Hold>,
    surface: Option<WlSurface>,
    touches: Vec<WlTouch>,
    tablet: Option<TabletSeat>,
    pen: Option<(Tool, Device)>,
    move_serials: Vec<u32>,
    grips: Vec<WlSurface>,
    resized: Vec<u32>,
    size_hints: Vec<(bool, i32, i32)>,
    window_mode_requests: Vec<WindowCommand>,
    legacy_cursors: Vec<bool>,
    cursor_buffers: Vec<wayland_server::backend::ObjectId>,
    cursor_scales: Vec<i32>,
    builtin_cursor: bool,
    replacement_tablet: Option<Device>,
    check_mouse_cursor: bool,
    mouse_cursor: Option<WlSurface>,
    mouse_cursor_legacy: bool,
    mouse_cursor_rescaled: bool,
    outputs: Vec<(bool, WlOutput)>,
    activation_events: Option<mpsc::Sender<String>>,
    drag_probe: drag_cancel::Probe,
    ime_probe: ime_teardown::Probe,
    activation_commits: u32,
    blur_manager: Option<blur_protocol::Manager>,
    blur_events: Option<mpsc::Sender<&'static str>>,
    fractional_scale: Option<scale_protocol::Fractional>,
    viewport_destinations: Vec<(i32, i32)>,
    viewport_sources: Vec<(f64, f64)>,
    frame_callbacks: Vec<WlCallback>,
    input_regions: usize,
    dialog_exports: Vec<(&'static str, bool)>,
    icon_events: Option<mpsc::Sender<icon_protocol::Event>>,
    primary_selections: Vec<usize>,
}

macro_rules! globals {
    ($advertise:ident; $($ty:ty => $version:expr),* $(,)?) => {
        fn $advertise(handle: &DisplayHandle) {
            $(handle.create_global::<SeatServer, $ty, _>($version, ());)*
        }
        $(
            impl GlobalDispatch<$ty, ()> for SeatServer {
                fn bind(
                    _: &mut Self,
                    _: &DisplayHandle,
                    _: &Client,
                    id: New<$ty>,
                    _: &(),
                    init: &mut DataInit<'_, Self>,
                ) {
                    init.init(id, ());
                }
            }
        )*
    };
}
globals!(advertise_compositor; WlCompositor => 6);
globals!(
    advertise_shell;
    WlSubcompositor => 1,
    WlShm => 1,
    XdgWmBase => 4
);
globals!(advertise_tablet; Manager => 1);
fn advertise(handle: &DisplayHandle) {
    advertise_compositor(handle);
    advertise_shell(handle);
    advertise_tablet(handle);
}
globals!(advertise_cursor_shape; ShapeManager => 1);
globals!(advertise_activation; XdgActivationV1 => 1);
globals!(advertise_gestures; GestureManager => 3);

impl GlobalDispatch<WlSeat, ()> for SeatServer {
    fn bind(
        state: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        id: New<WlSeat>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        let seat = init.init(id, ());
        seat.capabilities(if state.keyboard_only {
            wl_seat::Capability::Keyboard
        } else if state.pointer_only {
            wl_seat::Capability::Pointer
        } else {
            wl_seat::Capability::Touch
        });
        state.seats.push(seat);
    }
}

impl GlobalDispatch<WlOutput, bool> for SeatServer {
    fn bind(
        state: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        id: New<WlOutput>,
        portrait: &bool,
        init: &mut DataInit<'_, Self>,
    ) {
        let output = init.init(id, *portrait);
        output.geometry(
            0,
            0,
            0,
            0,
            wl_output::Subpixel::Unknown,
            "Plico".into(),
            "Test".into(),
            if *portrait {
                wl_output::Transform::_90
            } else {
                wl_output::Transform::Normal
            },
        );
        let (width, height, refresh) = if *portrait {
            (2560, 1440, 60_000)
        } else {
            (1920, 1080, 120_000)
        };
        output.mode(wl_output::Mode::Current, width, height, refresh);
        output.scale(1);
        output.done();
        state.outputs.push((*portrait, output));
    }
}

impl Dispatch<WlOutput, bool> for SeatServer {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlOutput,
        _: wl_output::Request,
        _: &bool,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

macro_rules! requests {
    ($ty:ty, |$state:ident, $req:ident, $init:ident| $body:block) => {
        impl Dispatch<$ty, ()> for SeatServer {
            fn request(
                $state: &mut Self,
                _: &Client,
                _: &$ty,
                $req: <$ty as Resource>::Request,
                _: &(),
                _: &DisplayHandle,
                $init: &mut DataInit<'_, Self>,
            ) $body
        }
    };
    ($($ty:ty),*) => {
        $(requests!($ty, |_s, _req, _init| {});)*
    };
}
mod animated_cursor;
mod blur_protocol;
mod decoration_pointer;
mod dialog_export;
mod drag_cancel;
mod frame_protocol;
mod icon_protocol;
mod ime_teardown;
mod primary_protocol;
mod scale_protocol;
mod tablet_pad;
mod touch_geometry;

requests!(
    WlKeyboard,
    WlCallback,
    WlRegion,
    WlSubsurface,
    Device,
    TabletSeat,
    WlTouch,
    Swipe,
    Pinch,
    Hold
);
requests!(GestureManager, |state, req, init| {
    match req {
        gestures::Request::GetSwipeGesture { id, .. } => {
            init.init(id, ());
        }
        gestures::Request::GetPinchGesture { id, .. } => {
            init.init(id, ());
        }
        gestures::Request::GetHoldGesture { id, .. } => {
            state.hold = Some(init.init(id, ()));
        }
        _ => {}
    }
});
requests!(WlShm, |_state, req, init| {
    if let wl_shm::Request::CreatePool { id, .. } = req {
        init.init(id, ());
    }
});
requests!(WlShmPool, |state, req, init| {
    if let wl_shm_pool::Request::CreateBuffer {
        id,
        width,
        height,
        stride,
        format,
        ..
    } = req
    {
        let buffer = init.init(id, ());
        state.icon_event(icon_protocol::Event::Buffer(
            buffer.id(),
            width,
            height,
            stride,
            format,
        ));
    }
});
requests!(WlBuffer, |state, req, _init| {
    if matches!(req, wayland_server::protocol::wl_buffer::Request::Destroy) {
        state.icon_event(icon_protocol::Event::DestroyBuffer);
    }
});
requests!(WlSubcompositor, |state, req, init| {
    if let wl_subcompositor::Request::GetSubsurface { id, surface, .. } = req {
        state.grips.push(surface);
        init.init(id, ());
    }
});
requests!(XdgToplevel, |state, req, _init| {
    if let xdg_toplevel::Request::Move { serial, .. } = req {
        state.move_serials.push(serial);
    } else if let xdg_toplevel::Request::Resize { serial, edges, .. } = req {
        assert_eq!(
            edges,
            wayland_server::WEnum::Value(xdg_toplevel::ResizeEdge::Right)
        );
        state.resized.push(serial);
    } else if let xdg_toplevel::Request::SetMinSize { width, height } = req {
        state.size_hints.push((true, width, height));
    } else if let xdg_toplevel::Request::SetMaxSize { width, height } = req {
        state.size_hints.push((false, width, height));
    } else if let Some(mode) = match req {
        xdg_toplevel::Request::SetMaximized => Some(WindowCommand::SetMaximized(true)),
        xdg_toplevel::Request::UnsetMaximized => Some(WindowCommand::SetMaximized(false)),
        xdg_toplevel::Request::SetFullscreen { .. } => Some(WindowCommand::SetFullscreen(true)),
        xdg_toplevel::Request::UnsetFullscreen => Some(WindowCommand::SetFullscreen(false)),
        _ => None,
    } {
        state.window_mode_requests.push(mode);
    }
});
requests!(WlCompositor, |state, req, init| {
    match req {
        wl_compositor::Request::CreateSurface { id } => {
            state.surface.get_or_insert(init.init(id, ()));
        }
        wl_compositor::Request::CreateRegion { id } => {
            init.init(id, ());
        }
        _ => {}
    }
});
requests!(XdgWmBase, |state, req, init| {
    if let xdg_wm_base::Request::GetXdgSurface { id, surface } = req {
        state.toplevels.push(surface);
        state.xdg_surface = Some(init.init(id, ()));
    }
});
requests!(XdgSurface, |state, req, init| {
    if let xdg_surface::Request::GetToplevel { id } = req {
        state.xdg_toplevel = Some(init.init(id, ()));
    }
});
requests!(WlSeat, |state, req, init| {
    if let wl_seat::Request::GetTouch { id } = req {
        state.touches.push(init.init(id, ()));
    } else if let wl_seat::Request::GetKeyboard { id } = req {
        state.keyboards.push(init.init(id, ()));
    } else if let wl_seat::Request::GetPointer { id } = req {
        state.pointer = Some(init.init(id, ()));
    }
});
requests!(Manager, |state, req, init| {
    if let manager::Request::GetTabletSeat { tablet_seat, .. } = req {
        state.tablet = Some(init.init(tablet_seat, ()));
    }
});

requests!(ShapeManager, |_state, req, init| {
    if let shape_manager::Request::GetTabletToolV2 {
        cursor_shape_device,
        ..
    } = req
    {
        init.init(cursor_shape_device, ());
    }
});
requests!(ShapeDevice, |state, req, _init| {
    if let shape::Request::SetShape { serial, shape } = req {
        assert_eq!(serial, 1);
        assert_eq!(shape, wayland_server::WEnum::Value(shape::Shape::Crosshair));
        assert_eq!(
            state.move_serials,
            [2],
            "only the pen tip may move the window"
        );
        finish_pen(state);
    }
});

requests!(XdgActivationV1, |state, req, init| {
    match req {
        xdg_activation_v1::Request::GetActivationToken { id } => {
            init.init(id, ());
            state
                .activation_events
                .as_ref()
                .unwrap()
                .send("request".into())
                .unwrap();
        }
        xdg_activation_v1::Request::Activate { token, .. } => {
            state
                .activation_events
                .as_ref()
                .unwrap()
                .send(format!("activate {token}"))
                .unwrap();
        }
        _ => {}
    }
});
impl Dispatch<XdgActivationTokenV1, ()> for SeatServer {
    fn request(
        state: &mut Self,
        _: &Client,
        request: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let event = match event {
            xdg_activation_token_v1::Request::Commit => {
                state.activation_commits += 1;
                request.done(format!("generated {}", state.activation_commits));
                return;
            }
            xdg_activation_token_v1::Request::Destroy => "destroy".into(),
            xdg_activation_token_v1::Request::SetAppId { app_id } => format!("app {app_id}"),
            xdg_activation_token_v1::Request::SetSurface { surface } => {
                let index = state
                    .toplevels
                    .iter()
                    .position(|window| *window == surface)
                    .unwrap();
                format!("source surface {index}")
            }
            xdg_activation_token_v1::Request::SetSerial { serial, seat } => {
                assert_eq!(state.seats.first(), Some(&seat));
                format!("serial {serial}")
            }
            _ => return,
        };
        state
            .activation_events
            .as_ref()
            .unwrap()
            .send(event)
            .unwrap();
    }
}

#[test]
fn activation_waits_for_mapping_and_releases_each_request() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, rx) = mpsc::channel::<()>();
    let (events, observed) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        advertise_activation(&dh);
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            activation_events: Some(events),
            ..Default::default()
        };
        while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(Duration::from_millis(1)) {
            display.dispatch_clients(&mut state).unwrap();
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let first = plico_renderer::platform::initial_window_resource_key(0);
    let second = plico_renderer::platform::initial_window_resource_key(1);
    let third = plico_renderer::platform::initial_window_resource_key(2);
    let options = WindowOptions::new()
        .app_id("dev.plico.ActivationTest")
        .activate_on_show(false);
    driver.open(first, options.clone()).unwrap();
    driver.command(first, WindowCommand::Show);
    driver.command(first, WindowCommand::Show);
    let expect = |driver: &mut WaylandLoop, event: &str| {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            driver.dispatch(Some(Duration::from_millis(10))).unwrap();
            if let Ok(actual) = observed.try_recv() {
                assert_eq!(actual, event);
                return;
            }
        }
        panic!("no activation event {event}");
    };
    expect(&mut driver, "request");
    expect(&mut driver, "app dev.plico.ActivationTest");
    expect(&mut driver, "destroy");
    assert!(observed.try_recv().is_err());
    let map = |driver: &mut WaylandLoop, key| {
        let window = driver.state.windows.get_mut(&key).unwrap();
        window.mapped = true;
        window.activate_after_map(driver.state.activation.as_ref());
    };
    map(&mut driver, first);
    map(&mut driver, first);
    expect(&mut driver, "activate generated 1");

    driver.open(second, options.clone()).unwrap();
    driver.command(second, WindowCommand::Show);
    assert!(driver.activate_with_token(second, "explicit"));
    map(&mut driver, second);
    expect(&mut driver, "request");
    expect(&mut driver, "app dev.plico.ActivationTest");
    expect(&mut driver, "destroy");
    expect(&mut driver, "activate explicit");
    assert!(observed.try_recv().is_err());

    driver.open(third, options).unwrap();
    driver.command(third, WindowCommand::RequestAttention);
    expect(&mut driver, "request");
    expect(&mut driver, "source surface 2");
    expect(&mut driver, "destroy");

    driver.command(third, WindowCommand::Show);
    driver.command(third, WindowCommand::RequestAttention);
    let seat = &mut driver.state.devices[0];
    seat.input.remember(input::Grab::new(
        first,
        &seat.seat,
        73,
        input::Origin::Mouse,
    ));
    driver.command(third, WindowCommand::Show);
    driver.command(third, WindowCommand::Show);
    expect(&mut driver, "request");
    expect(&mut driver, "app dev.plico.ActivationTest");
    expect(&mut driver, "destroy");
    expect(&mut driver, "request");
    expect(&mut driver, "serial 73");
    expect(&mut driver, "source surface 0");
    expect(&mut driver, "app dev.plico.ActivationTest");
    expect(&mut driver, "destroy");
    // Another actual input before the target maps supersedes its buffered
    // token. Repeated Show commands for one input still share one request.
    let seat = &mut driver.state.devices[0];
    let old_input = seat.input.recent().unwrap().at;
    let mut next_input = input::Grab::new(first, &seat.seat, 74, input::Origin::Mouse);
    next_input.at = old_input + Duration::from_nanos(1);
    seat.input.remember(next_input);
    driver.command(third, WindowCommand::Show);
    driver.command(third, WindowCommand::Show);
    expect(&mut driver, "request");
    expect(&mut driver, "serial 74");
    expect(&mut driver, "source surface 0");
    expect(&mut driver, "app dev.plico.ActivationTest");
    expect(&mut driver, "destroy");
    map(&mut driver, third);
    expect(&mut driver, "activate generated 6");
    assert!(observed.try_recv().is_err());

    // Attention never borrows the recent input serial of another window.
    driver.command(third, WindowCommand::RequestAttention);
    expect(&mut driver, "request");
    expect(&mut driver, "source surface 2");
    expect(&mut driver, "destroy");
    expect(&mut driver, "activate generated 7");

    driver
        .state
        .windows
        .get_mut(&third)
        .unwrap()
        .focused_seats
        .push((0, plico::Modifiers::empty()));
    driver.command(third, WindowCommand::RequestAttention);
    driver.sync_outputs().unwrap();
    assert!(observed.try_recv().is_err());
    drop(stop);
    worker.join().unwrap();
}

requests!(WlSurface, |state, req, init| {
    match req {
        wl_surface::Request::Attach {
            buffer: Some(buffer),
            ..
        } => {
            state.cursor_buffers.push(buffer.id());
        }
        wl_surface::Request::SetBufferScale { scale } => state.cursor_scales.push(scale),
        wl_surface::Request::SetInputRegion { region: Some(_) } => state.input_regions += 1,
        wl_surface::Request::Commit => state.icon_event(icon_protocol::Event::Commit),
        wl_surface::Request::Frame { callback } => {
            state.frame_callbacks.push(init.init(callback, ()));
        }
        _ => {}
    }
});
requests!(WlPointer, |state, req, _init| {
    if !state.check_mouse_cursor {
        return;
    }
    if let wl_pointer::Request::SetCursor {
        serial,
        surface: Some(surface),
        hotspot_x,
        hotspot_y,
    } = req
    {
        assert_eq!(serial, 31);
        assert_eq!((hotspot_x, hotspot_y), (1, 1));
        if let Some(cursor) = &state.mouse_cursor {
            assert_eq!(*cursor, surface);
            if state.mouse_cursor_legacy && state.cursor_scales.len() == 3 {
                assert_eq!(state.cursor_scales, [1, 2, 1]);
                assert_ne!(state.cursor_buffers[1], state.cursor_buffers[2]);
                state.mouse_cursor_rescaled = true;
            } else {
                assert_eq!(state.cursor_scales, [1, 2]);
                assert_ne!(state.cursor_buffers[0], state.cursor_buffers[1]);
                state.mouse_cursor_rescaled = !state.mouse_cursor_legacy;
            }
        } else {
            state.mouse_cursor = Some(surface.clone());
            if state.mouse_cursor_legacy {
                for (portrait, output) in &state.outputs {
                    if *portrait {
                        output.scale(2);
                        output.done();
                    }
                    surface.enter(output);
                }
            } else {
                surface.preferred_buffer_scale(2);
            }
        }
    }
});
requests!(Tool, |state, req, _init| {
    if let tablet_tool::Request::SetCursor {
        serial,
        surface,
        hotspot_x,
        hotspot_y,
    } = req
    {
        assert_eq!(serial, 1);
        assert_eq!(
            (hotspot_x, hotspot_y),
            if surface.is_some() { (1, 1) } else { (0, 0) },
        );
        state.legacy_cursors.push(surface.is_some());
        if state.legacy_cursors.len() == 3 {
            assert_eq!(state.legacy_cursors, [true, false, true]);
            if state.builtin_cursor {
                assert_eq!(state.cursor_buffers.len(), 1);
                assert_eq!(state.cursor_scales, [2]);
            } else {
                assert_eq!(state.cursor_buffers.len(), 2);
                assert_eq!(state.cursor_buffers[0], state.cursor_buffers[1]);
            }
            assert_eq!(
                state.move_serials,
                [2],
                "only the pen tip may move the window"
            );
            finish_pen(state);
        }
    }
});

fn finish_pen(state: &mut SeatServer) {
    let (pen, device) = state.pen.take().expect("duplicate cursor request");
    if state.replacement_tablet.is_none() {
        pen.removed();
    }
    device.removed();
    let surface = state.surface.as_ref().unwrap();
    send_touch(surface, state.touches.first().unwrap());
    if let Some(tablet) = state.replacement_tablet.take() {
        pen.proximity_in(8, &tablet, surface);
        pen.motion(22., 30.);
        pen.down(9);
        pen.up();
        pen.down(10);
        pen.frame(10);
        pen.up();
        pen.proximity_out();
        pen.frame(11);
    }
}

#[test]
fn removing_pointer_capability_cancels_active_hold() {
    check_hold_cancellation(false);
}

#[test]
fn releasing_a_surface_cancels_a_hold_and_continuous_scroll() {
    check_hold_cancellation(true);
}

#[test]
fn mouse_release_can_open_a_popup_until_pointer_focus_leaves() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (leave, commands) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            pointer_only: true,
            ..Default::default()
        };
        let mut sent_press = false;
        loop {
            display.dispatch_clients(&mut state).unwrap();
            if let (Some(pointer), Some(surface)) = (&state.pointer, state.toplevels.first()) {
                if !sent_press {
                    pointer.enter(31, surface, 10., 12.);
                    pointer.button(32, 10, 0x110, wl_pointer::ButtonState::Pressed);
                    pointer.button(33, 11, 0x110, wl_pointer::ButtonState::Released);
                    pointer.frame();
                    sent_press = true;
                }
                match commands.try_recv() {
                    Ok(()) => {
                        pointer.leave(34, surface);
                        pointer.frame();
                    }
                    Err(mpsc::TryRecvError::Disconnected) => break,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            display.flush_clients().unwrap();
            thread::sleep(Duration::from_millis(1));
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let mut wait_for = |phase| {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            driver.dispatch(Some(Duration::from_millis(25))).unwrap();
            if driver.events(key).unwrap().0.drain(..).any(
                |packet| matches!(packet.event, UiEvent::Pointer(pointer) if pointer.phase == phase),
            ) {
                return driver.state.devices[0].input.recent().map(|grab| grab.serial);
            }
            assert!(Instant::now() < deadline, "missing pointer phase {phase:?}");
        }
    };
    assert_eq!(wait_for(PointerPhase::Up), Some(32));
    leave.send(()).unwrap();
    assert_eq!(wait_for(PointerPhase::Leave), None);
    drop(leave);
    worker.join().unwrap();
}

fn check_hold_cancellation(remove_surface: bool) {
    use plico_renderer::{GestureEvent, GesturePhase, Point};

    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, rx) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        advertise_gestures(&dh);
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            pointer_only: true,
            ..Default::default()
        };
        let mut sent = false;
        let mut touch_requested = false;
        while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(Duration::from_millis(1)) {
            display.dispatch_clients(&mut state).unwrap();
            if remove_surface
                && !touch_requested
                && let Some(seat) = state.seats.first()
            {
                seat.capabilities(wl_seat::Capability::Pointer | wl_seat::Capability::Touch);
                touch_requested = true;
            }
            if !sent
                && (!remove_surface || !state.touches.is_empty())
                && let (Some(pointer), Some(hold), Some(surface), Some(seat)) = (
                    &state.pointer,
                    &state.hold,
                    state.toplevels.first(),
                    state.seats.first(),
                )
            {
                pointer.enter(31, surface, 10.5, 12.25);
                pointer.frame();
                hold.begin(32, 10, surface, 3);
                if remove_surface {
                    let touch = &state.touches[0];
                    touch.down(34, 10, surface, 1, 20., 24.);
                    touch.frame();
                    pointer.button(35, 11, 0x110, wl_pointer::ButtonState::Pressed);
                    pointer.frame();
                    pointer.axis_source(wl_pointer::AxisSource::Continuous);
                    pointer.axis(11, wl_pointer::Axis::VerticalScroll, 9.);
                    pointer.frame();
                    pointer.motion(12, 30., 40.);
                    pointer.frame();
                } else {
                    pointer.button(33, 11, 0x117, wl_pointer::ButtonState::Pressed);
                    pointer.frame();
                    pointer.motion(12, 30., 40.);
                    pointer.frame();
                    seat.capabilities(wl_seat::Capability::empty());
                }
                sent = true;
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    let mut holds = Vec::new();
    let mut mouse = Vec::new();
    let mut wheel_started = false;
    let mut pointer_moved = false;
    while (if remove_surface {
        !wheel_started || !pointer_moved
    } else {
        holds.len() < 2
    }) && Instant::now() < until
    {
        driver.dispatch(Some(Duration::from_millis(50))).unwrap();
        for packet in driver.events(key).unwrap().0.drain(..) {
            match packet.event {
                UiEvent::Gesture(gesture @ GestureEvent::Hold { .. }) => holds.push(gesture),
                UiEvent::Wheel(wheel) => wheel_started |= wheel.phase == GesturePhase::Started,
                UiEvent::Pointer(pointer) if pointer.phase != PointerPhase::Enter => {
                    pointer_moved |= pointer.phase == PointerPhase::Move;
                    mouse.push((
                        pointer.phase,
                        pointer.button,
                        pointer.buttons,
                        pointer.position,
                    ));
                }
                _ => {}
            }
        }
    }
    if remove_surface {
        assert!(wheel_started && pointer_moved);
        let mut wheel_cancelled = false;
        let mut pointers = Vec::new();
        for packet in driver.remove(key).0 {
            match packet.event {
                UiEvent::Gesture(gesture @ GestureEvent::Hold { .. }) => holds.push(gesture),
                UiEvent::Wheel(wheel) => {
                    assert_eq!(wheel.phase, GesturePhase::Cancelled);
                    assert_eq!(wheel.delta_y, 0.);
                    assert_eq!(wheel.position, Point { x: 10.5, y: 12.25 });
                    wheel_cancelled = true;
                }
                UiEvent::Pointer(pointer) => {
                    assert_eq!(pointer.phase, PointerPhase::Cancel);
                    assert_eq!(pointer.button, None);
                    assert_eq!(pointer.buttons, 0);
                    pointers.push((pointer.properties.pointer_type, pointer.position));
                }
                other => panic!("unexpected teardown event: {other:?}"),
            }
        }
        assert!(wheel_cancelled);
        assert_eq!(
            pointers,
            [
                (PointerType::Mouse, Point { x: 30., y: 40. }),
                (PointerType::Touch, Point { x: 20., y: 24. }),
            ],
        );
    } else {
        assert_eq!(
            mouse,
            [
                (
                    PointerPhase::Down,
                    Some(PointerButton::Other(7)),
                    1 << 7,
                    Point { x: 10.5, y: 12.25 },
                ),
                (PointerPhase::Move, None, 1 << 7, Point { x: 30., y: 40. }),
                (PointerPhase::Cancel, None, 0, Point { x: 30., y: 40. }),
            ],
        );
    }
    drop(stop);
    worker.join().unwrap();
    let expected = |phase| GestureEvent::Hold {
        position: Some(Point { x: 10.5, y: 12.25 }),
        fingers: Some(3),
        phase,
    };
    assert_eq!(
        holds,
        [
            expected(GesturePhase::Started),
            expected(GesturePhase::Cancelled)
        ]
    );
}

#[test]
fn monitor_mode_tracks_surface_membership_mode_changes_and_hot_unplug() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (advance, steps) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise_shell(&dh);
        dh.create_global::<SeatServer, WlCompositor, _>(4, ());
        dh.create_global::<SeatServer, WlOutput, _>(3, false);
        let mut portrait_global = Some(dh.create_global::<SeatServer, WlOutput, _>(3, true));
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        let mut phase = 0;
        loop {
            if phase == 0 {
                thread::sleep(Duration::from_millis(1));
            } else {
                match steps.recv_timeout(Duration::from_millis(1)) {
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Ok(()) => phase += 1,
                }
            }
            display.dispatch_clients(&mut state).unwrap();
            if let Some(surface) = state.toplevels.first()
                && state.outputs.len() == 2
            {
                let (_, landscape) = state
                    .outputs
                    .iter()
                    .find(|(portrait, _)| !portrait)
                    .unwrap();
                let (_, portrait) = state
                    .outputs
                    .iter()
                    .find(|(portrait, _)| *portrait)
                    .unwrap();
                match phase {
                    0 => {
                        portrait.scale(2);
                        portrait.done();
                        surface.enter(landscape);
                        surface.enter(portrait);
                        phase += 1;
                    }
                    2 => {
                        surface.leave(landscape);
                        phase += 1;
                    }
                    4 => {
                        portrait.mode(wl_output::Mode::Current, 2560, 1440, 75_000);
                        portrait.done();
                        phase += 1;
                    }
                    6 => {
                        portrait.scale(3);
                        portrait.done();
                        surface.enter(landscape);
                        phase += 1;
                    }
                    8 => {
                        // No surface.leave when the output global disappears.
                        dh.remove_global::<SeatServer>(portrait_global.take().unwrap());
                        phase += 1;
                    }
                    10 => {
                        surface.leave(landscape);
                        phase += 1;
                    }
                    _ => {}
                }
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    for expected in [
        (Some([1920, 1080]), Some(120_000), 2.),
        (Some([1440, 2560]), Some(60_000), 2.),
        (Some([1440, 2560]), Some(75_000), 2.),
        (Some([1440, 2560]), Some(75_000), 3.),
        (Some([1920, 1080]), Some(120_000), 1.),
        (None, None, 1.),
    ] {
        let until = Instant::now() + Duration::from_secs(2);
        loop {
            let actual = (
                driver.monitor_size(key),
                driver.monitor_refresh_millihertz(key),
                driver.state.windows[&key].metrics.scale_factor,
            );
            if actual == expected {
                break;
            }
            if Instant::now() >= until {
                assert_eq!(actual, expected);
            }
            driver.dispatch(Some(Duration::from_millis(50))).unwrap();
        }
        if expected.0.is_some() {
            advance.send(()).unwrap();
        }
    }
    drop(advance);
    worker.join().unwrap();
}

// Xcursor reads the search path from the environment. Isolate it from other
// tests and the developer's desktop theme by running the test in a child.
fn in_cursor_fixture(test: &str, cursor_name: Option<&str>) -> bool {
    cursor_fixture(test, cursor_name, &[(24, 2, 1, 0), (48, 4, 2, 0)])
}

fn cursor_fixture(test: &str, cursor_name: Option<&str>, frames: &[(u32, u32, u32, u32)]) -> bool {
    const FIXTURE: &str = "PLICO_TEST_XCURSOR_FIXTURE";
    if std::env::var_os(FIXTURE).is_some() {
        return true;
    }

    let dir = tempfile::tempdir().unwrap();
    let cursors = dir.path().join("plico-test/cursors");
    std::fs::create_dir_all(&cursors).unwrap();
    let mut cursor = b"Xcur".to_vec();
    const IMAGE: u32 = 0xfffd_0002;
    let count = frames.len() as u32;
    let mut words = vec![16_u32, 0x0001_0000, count];
    let mut offset = 16 + count * 12;
    for &(size, side, _, _) in frames {
        words.extend([IMAGE, size, offset]);
        offset += 36 + side * side * 4;
    }
    for &(size, side, hotspot, delay) in frames {
        words.extend([36, IMAGE, size, 1, side, side, hotspot, hotspot, delay]);
        words.extend(std::iter::repeat_n(0xff00_0000, (side * side) as usize));
    }
    cursor.extend(words.into_iter().flat_map(u32::to_le_bytes));
    if let Some(cursor_name) = cursor_name {
        std::fs::write(cursors.join(cursor_name), cursor).unwrap();
    }

    let (_, module) = module_path!().split_once("::").unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("{module}::{test}")])
        .env(FIXTURE, "1")
        .env("XCURSOR_PATH", dir.path())
        .env("XCURSOR_THEME", "plico-test")
        .env("XCURSOR_SIZE", "24")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
    false
}

#[test]
fn stationary_mouse_plays_its_themed_cursor_until_leave() {
    if cursor_fixture(
        "stationary_mouse_plays_its_themed_cursor_until_leave",
        Some("wait"),
        &[(24, 2, 1, 30), (24, 2, 1, 80)],
    ) {
        animated_cursor::exercise_mouse();
    }
}

#[test]
fn mouse_fallback_cursor_reloads_at_new_output_scale_without_pointer_motion() {
    if in_cursor_fixture(
        "mouse_fallback_cursor_reloads_at_new_output_scale_without_pointer_motion",
        Some("left_ptr"),
    ) {
        mouse_cursor_follows_scale(false);
    }
}

#[test]
fn mouse_builtin_cursor_follows_scale_without_system_theme() {
    if in_cursor_fixture(
        "mouse_builtin_cursor_follows_scale_without_system_theme",
        None,
    ) {
        mouse_cursor_follows_scale(false);
    }
}

#[test]
fn stationary_mouse_cursor_reloads_after_output_hot_unplug() {
    if in_cursor_fixture(
        "stationary_mouse_cursor_reloads_after_output_hot_unplug",
        Some("left_ptr"),
    ) {
        mouse_cursor_follows_scale(true);
    }
}

fn mouse_cursor_follows_scale(legacy: bool) {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, rx) = mpsc::channel::<()>();
    let (scaled, result) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        let mut unplug = if legacy {
            advertise_shell(&dh);
            dh.create_global::<SeatServer, WlCompositor, _>(4, ());
            dh.create_global::<SeatServer, WlOutput, _>(3, false);
            Some(dh.create_global::<SeatServer, WlOutput, _>(3, true))
        } else {
            advertise(&dh);
            None
        };
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            pointer_only: true,
            check_mouse_cursor: true,
            mouse_cursor_legacy: legacy,
            ..Default::default()
        };
        let mut entered = false;
        while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(Duration::from_millis(1)) {
            display.dispatch_clients(&mut state).unwrap();
            if !entered
                && let (Some(pointer), Some(surface)) = (&state.pointer, state.toplevels.first())
            {
                pointer.enter(31, surface, 10., 12.);
                pointer.frame();
                entered = true;
            }
            if state.mouse_cursor_rescaled {
                scaled.send(()).unwrap();
                break;
            }
            if state.cursor_scales == [1, 2]
                && let Some(global) = unplug.take()
            {
                dh.remove_global::<SeatServer>(global);
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        let dispatch = driver.dispatch(Some(Duration::from_millis(50)));
        if result.try_recv().is_ok() {
            worker.join().unwrap();
            return;
        }
        dispatch.unwrap();
        if driver.state.devices[0].pointer_target == Some(key) {
            driver.state.devices[0].input.update_cursor(
                &driver.conn,
                plico::CursorStyle::Crosshair,
                &driver.state.shm,
            );
        }
    }
    drop(stop);
    worker.join().unwrap();
    panic!("stationary mouse cursor did not reload after the compositor changed its scale");
}

fn add_tablet(client: &Client, dh: &DisplayHandle, seat: &TabletSeat) -> Device {
    let device = client
        .create_resource::<Device, _, SeatServer>(dh, 1, ())
        .unwrap();
    seat.tablet_added(&device);
    device.name("Plico test tablet".into());
    device.done();
    device
}

fn send_input(
    client: &Client,
    dh: &DisplayHandle,
    surface: &WlSurface,
    seat: &TabletSeat,
    kind: tablet_tool::Type,
) -> (Tool, Device) {
    let device = add_tablet(client, dh, seat);
    let pen = client
        .create_resource::<Tool, _, SeatServer>(dh, 1, ())
        .unwrap();
    seat.tool_added(&pen);
    pen._type(kind);
    pen.done();
    pen.proximity_in(1, &device, surface);
    pen.motion(10.5, 26.);
    pen.frame(1);
    pen.down(2);
    pen.pressure(32768);
    pen.tilt(-10., 20.);
    pen.frame(2);
    pen.button(3, 0x14b, ButtonState::Pressed);
    pen.frame(3);
    pen.wheel(3.75, 0);
    pen.wheel(11.25, 1);
    pen.wheel(-28., -2);
    pen.frame(4);
    (pen, device)
}
fn send_touch(surface: &WlSurface, touch: &WlTouch) {
    touch.down(4, 4, surface, 7, 90., 41.);
    touch.frame();
    touch.motion(4, 7, 100., 41.);
    touch.frame();
    touch.cancel();
    touch.down(5, 5, surface, 8, 91., 42.);
    touch.up(6, 6, 8);
    touch.frame();
    touch.down(7, 7, surface, 7, 90., 41.);
    touch.frame();
    touch.cancel();
}

#[test]
fn tablet_unplug_with_live_tool_and_touch_cancel_release_contacts() {
    pen_removal_and_touch_cancel(true, false);
}

#[test]
fn tablet_cursor_without_cursor_shape() {
    if in_cursor_fixture("tablet_cursor_without_cursor_shape", Some("crosshair")) {
        pen_removal_and_touch_cancel(false, false);
    }
}

#[test]
fn tablet_builtin_cursor_without_system_theme() {
    if in_cursor_fixture("tablet_builtin_cursor_without_system_theme", None) {
        pen_removal_and_touch_cancel(false, true);
    }
}

fn pen_removal_and_touch_cancel(cursor_shape: bool, builtin_cursor: bool) {
    let (kind, expected_kind) = if cursor_shape {
        (
            tablet_tool::Type::Eraser,
            plico_renderer::TabletToolKind::Eraser,
        )
    } else {
        (tablet_tool::Type::Pen, plico_renderer::TabletToolKind::Pen)
    };
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, rx) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        if cursor_shape {
            advertise_cursor_shape(&dh);
        }
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        let client = dh.insert_client(server, Arc::new(())).unwrap();
        let mut server = SeatServer {
            builtin_cursor,
            ..Default::default()
        };
        let mut sent = false;
        while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(Duration::from_millis(1)) {
            display.dispatch_clients(&mut server).unwrap();
            if !sent
                && let (Some(surface), Some(tablet), Some(_touch)) =
                    (&server.surface, &server.tablet, server.touches.first())
            {
                server.pen = Some(send_input(&client, &dh, surface, tablet, kind));
                if cursor_shape {
                    server.replacement_tablet = Some(add_tablet(&client, &dh, tablet));
                }
                sent = true;
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    let mut events = vec![];
    let mut presses = vec![];
    let mut wheel = vec![];
    let mut cursor_set = false;
    let expected_events = if cursor_shape { 18 } else { 12 };
    while events.len() < expected_events && Instant::now() < until {
        driver.dispatch(Some(Duration::from_millis(50))).unwrap();
        if !cursor_set
            && driver.state.devices[0]
                .input
                .recent()
                .is_some_and(|g| g.serial == 3)
        {
            cursor_set = true;
            let other = plico_renderer::platform::initial_window_resource_key(1);
            assert!(
                driver.state.devices[0]
                    .input
                    .take_press(other, None)
                    .is_none()
            );
            assert!(
                driver.state.devices[0]
                    .input
                    .take_press(key, Some(true))
                    .is_none()
            );
            assert!(
                driver.state.devices[0]
                    .input
                    .take_pointer_press(
                        key,
                        plico_renderer::PointerProperties {
                            pointer_type: PointerType::Mouse,
                            ..Default::default()
                        },
                        2,
                    )
                    .is_none()
            );
            let device = &mut driver.state.devices[0];
            let mouse = plico_renderer::PointerProperties {
                pointer_type: PointerType::Mouse,
                ..Default::default()
            };
            device.input.press(input::Grab::new(
                key,
                &device.seat,
                42,
                input::Origin::Mouse,
            ));
            device.input.press(input::Grab::new(
                key,
                &device.seat,
                43,
                input::Origin::Touch(7),
            ));
            let touch = |contact| plico_renderer::PointerProperties {
                id: plico_renderer::PointerId {
                    lo: contact,
                    hi: 1 << 29,
                },
                pointer_type: PointerType::Touch,
                ..Default::default()
            };
            assert!(device.input.take_pointer_press(key, touch(8), 43).is_none());
            assert_eq!(
                device
                    .input
                    .take_pointer_press(key, touch(7), 43)
                    .unwrap()
                    .serial,
                43
            );
            device.input.press(input::Grab::new(
                key,
                &device.seat,
                44,
                input::Origin::Mouse,
            ));
            assert!(device.input.take_pointer_press(key, mouse, 42).is_none());
            assert_eq!(
                device
                    .input
                    .take_pointer_press(key, mouse, 44)
                    .unwrap()
                    .serial,
                44
            );
            assert!(device.input.take_pointer_press(key, mouse, 44).is_none());
            // Neither of the two other presses overwrote the pen tip grab.
            driver.command(key, WindowCommand::StartDragging);
            driver.command(key, WindowCommand::StartDragging);
            use plico::CursorStyle::{Crosshair, Hidden};
            let styles: &[_] = if cursor_shape {
                &[Crosshair]
            } else {
                &[Crosshair, Hidden, Crosshair]
            };
            let host = tablet::CursorHost {
                conn: &driver.conn,
                queue: &driver.qh,
                compositor: &driver.state.compositor,
                shm: &driver.state.shm,
                scale: 2.,
            };
            for &style in styles {
                driver.state.devices[0]
                    .tablet
                    .update_cursor(key, style, &host);
            }
        }

        for packet in driver.events(key).unwrap().0.drain(..) {
            match packet.event {
                UiEvent::Pointer(p) => {
                    events.push(p);
                    presses.push(packet.stamp.press_serial());
                }
                UiEvent::Wheel(event) => {
                    assert_eq!(packet.stamp.press_serial(), None);
                    wheel.push(event);
                }
                _ => {}
            }
        }
    }
    drop(stop);
    worker.join().unwrap();
    use PointerPhase::*;
    let mut phases = vec![
        Enter, Down, Down, Cancel, Leave, Down, Move, Cancel, Down, Up, Down, Cancel,
    ];
    if cursor_shape {
        phases.extend([Enter, Down, Up, Down, Up, Leave]);
    }
    assert_eq!(events.iter().map(|p| p.phase).collect::<Vec<_>>(), phases);
    if cursor_shape {
        assert_eq!(events[12].properties.id, events[0].properties.id);
        assert_eq!(events[12].properties.tablet_tool, Some(expected_kind));
        assert_eq!((events[12].position.x, events[12].position.y), (22., 30.));
        assert_eq!(events[12].buttons, 0);
        assert_eq!(presses[12..], [None, Some(9), None, Some(10), None, None]);
        assert_eq!(
            events[13..17]
                .iter()
                .map(|event| event.buttons)
                .collect::<Vec<_>>(),
            [1, 0, 1, 0]
        );
    }
    assert_eq!(events[1].properties.pointer_type, PointerType::Pen);
    assert_eq!(events[1].properties.tablet_tool, Some(expected_kind));
    assert_eq!(events[1].properties.pressure, Some(32768. / 65535.));
    assert_eq!(events[1].properties.tilt_x, Some(-10.));
    assert_eq!(events[2].button, Some(PointerButton::Secondary));
    assert_eq!(events[2].buttons, 5);
    assert_eq!(presses[1..3], [Some(2), Some(2)]);
    assert_eq!(
        wheel.iter().map(|event| event.delta_y).collect::<Vec<_>>(),
        [
            plico_renderer::WHEEL_LINE_DELTA,
            -2. * plico_renderer::WHEEL_LINE_DELTA
        ]
    );
    for event in wheel {
        assert_eq!((event.position.x, event.position.y), (10.5, 26.));
        assert_eq!(event.delta_x, 0.);
        assert_eq!(event.delta_mode, plico_renderer::WheelDeltaMode::Line);
    }
    assert_eq!(events[3].buttons, 0);
    assert_eq!(events[5].properties.pointer_type, PointerType::Touch);
    assert_eq!(presses[5..8], [Some(4), Some(4), None]);
    assert_eq!(events[6].properties.id, events[10].properties.id);
    assert_eq!(presses[10], Some(7));
    assert!(events[8].properties.primary);
    assert!(
        driver.state.devices[0]
            .input
            .take_press(key, None)
            .is_none()
    );
    assert!(driver.state.devices[0].input.popup_grab(key).is_none());
}

#[test]
fn touch_and_pen_resize_without_dispatching_content_clicks() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (tx, rx) = mpsc::channel();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        let client = dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if let (Some(surface), Some(tablet), Some(touch)) =
                (state.grips.first(), &state.tablet, state.touches.first())
                && state.pen.is_none()
            {
                assert_eq!(state.grips.len(), 1, "only the right edge is enabled");
                let (pen, device) =
                    send_input(&client, &dh, surface, tablet, tablet_tool::Type::Pen);
                pen.up();
                pen.down(5);
                pen.up();
                pen.down(7);
                pen.up();
                pen.proximity_out();
                pen.frame(7);
                state.pen = Some((pen, device));
                touch.down(8, 8, surface, 15, 3., 150.);
                touch.frame();
                touch.up(9, 9, 15);
                touch.frame();
            }
            display.flush_clients().unwrap();
            if state.resized.len() >= 4 {
                tx.send(state.resized.clone()).unwrap();
                break;
            }
        }
        let _ = shutdown.recv();
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver
        .open(
            key,
            WindowOptions::new()
                .decorations(false)
                .resize_edges(plico_renderer::WindowResizeEdges::RIGHT),
        )
        .unwrap();
    let state = &mut driver.state;
    state.windows.get_mut(&key).unwrap().configure_grips(
        &driver.qh,
        &state.shm,
        state.sub.as_deref(),
    );
    let until = Instant::now() + Duration::from_secs(2);
    let serials = loop {
        driver.dispatch(Some(Duration::from_millis(10))).unwrap();
        if let Ok(serials) = rx.try_recv() {
            break serials;
        }
        assert!(Instant::now() < until, "missing compositor resize");
    };
    assert_eq!(serials, [2, 5, 7, 8]);
    assert!(driver.events(key).unwrap().is_empty());
    drop(stop);
    worker.join().unwrap();
}

#[test]
fn removing_a_seat_cancels_only_its_own_contacts() {
    concurrent_touch(true)
}
#[test]
fn losing_capabilities_preserves_the_other_seat() {
    concurrent_touch(false)
}
fn concurrent_touch(remove: bool) {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        let mut first = Some(dh.create_global::<SeatServer, WlSeat, _>(5, ()));
        dh.create_global::<SeatServer, WlSeat, _>(5, ());
        let _client = dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if let Some(surface) = &state.surface
                && let [touch, other] = state.touches.as_slice()
                && let Some(old) = first.take()
            {
                // Contact ids are local to the seat, even on the same surface.
                touch.down(10, 10, surface, 1, 10., 20.);
                touch.frame();
                other.down(20, 20, surface, 1, 30., 40.);
                other.frame();
                if remove {
                    dh.remove_global::<SeatServer>(old);
                } else {
                    state.seats[0].capabilities(wl_seat::Capability::empty());
                }
                touch.down(12, 12, surface, 2, 99., 99.);
                touch.frame();
                other.up(21, 21, 1);
                other.frame();
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::new()).unwrap();
    let until = Instant::now() + Duration::from_secs(2);
    let mut contacts = vec![];
    while contacts.len() < 4 && Instant::now() < until {
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
        for plico_window::WindowEvent { seat, event, .. } in driver.events(key).unwrap().0.drain(..)
        {
            if let UiEvent::Pointer(p) = event {
                assert!(p.properties.primary);
                contacts.push((seat, p.phase, p.position.x, p.properties.id.hi));
            }
        }
    }
    drop(stop);
    worker.join().unwrap();
    use PointerPhase::*;
    let touch = 1 << 29;
    assert_eq!(
        contacts,
        [
            (0, Down, 10., touch),
            (1, Down, 30., touch | 1),
            (0, Cancel, 10., touch),
            (1, Up, 30., touch | 1)
        ]
    );
    let d = driver.state.devices.iter_mut().find(|d| d.id == 1).unwrap();
    assert_eq!(d.input.recent().unwrap().serial, 20);
    assert!(d.input.take_press(key, None).is_none());
}

fn keyboard_keymap() -> (std::fs::File, u32) {
    use rustix::fs::{MemfdFlags, memfd_create};
    use std::io::Write;
    use xkbcommon::xkb;
    let map = xkb::Keymap::new_from_names(
        &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        "evdev",
        "pc105",
        "us",
        "intl",
        Some("compose:menu".into()),
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .unwrap();
    let mut bytes = map.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1).into_bytes();
    bytes.push(0);
    let mut file = std::fs::File::from(memfd_create("plico-keymap", MemfdFlags::CLOEXEC).unwrap());
    file.write_all(&bytes).unwrap();
    (file, bytes.len() as u32)
}

fn send_keys(keyboards: &[WlKeyboard], windows: &[WlSurface]) {
    use std::os::fd::AsFd;
    let (file, length) = keyboard_keymap();
    for (i, k) in keyboards.iter().enumerate() {
        k.keymap(wl_keyboard::KeymapFormat::XkbV1, file.as_fd(), length);
        k.repeat_info(0, 0);
        k.enter(i as u32 + 1, &windows[0], vec![]);
    }
    let (a, b) = (&keyboards[0], &keyboards[1]);
    a.key(2, 0, 40, wl_keyboard::KeyState::Pressed);
    a.key(2, 0, 40, wl_keyboard::KeyState::Released);
    b.modifiers(3, 1 << 3, 0, 0, 0); // Mod1 (Alt).
    a.modifiers(3, 1, 0, 0, 0); // Shift.
    a.leave(3, &windows[0]);
    b.modifiers(4, 0, 0, 0, 0);
    // Mutter can deliver the new modifier state before keyboard enter.
    a.modifiers(4, 1, 0, 0, 0);
    a.enter(5, &windows[1], vec![]);
    for (i, k) in keyboards.iter().enumerate() {
        k.key(6 + 2 * i as u32, 1, 30, wl_keyboard::KeyState::Pressed);
        k.key(7 + 2 * i as u32, 2, 30, wl_keyboard::KeyState::Released);
    }
    b.key(12, 3, 40, wl_keyboard::KeyState::Pressed);
    b.key(13, 4, 40, wl_keyboard::KeyState::Released);
    b.key(14, 5, 18, wl_keyboard::KeyState::Pressed);
    b.key(15, 6, 18, wl_keyboard::KeyState::Released);
    for (serial, code) in [(16, 127), (18, 24), (20, 46)] {
        b.key(serial, serial, code, wl_keyboard::KeyState::Pressed);
        b.key(
            serial + 1,
            serial + 1,
            code,
            wl_keyboard::KeyState::Released,
        );
    }
    b.leave(22, &windows[0]);
    a.leave(23, &windows[1]);
}

mod keyboard_repeat;

#[test]
fn keyboard_focus_is_aggregated_but_modifiers_and_text_follow_the_seat() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, shutdown) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        for _ in 0..2 {
            dh.create_global::<SeatServer, WlSeat, _>(5, ());
        }
        let _client = dh.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer {
            keyboard_only: true,
            ..Default::default()
        };
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            shutdown.recv_timeout(Duration::from_millis(1))
        {
            display.dispatch_clients(&mut state).unwrap();
            if state.keyboards.len() == 2 && state.toplevels.len() == 2 {
                send_keys(&state.keyboards, &state.toplevels);
                state.keyboards.clear();
            }
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let keys = [0, 1].map(plico_renderer::platform::initial_window_resource_key);
    for k in keys {
        driver.open(k, WindowOptions::new()).unwrap();
    }
    let until = Instant::now() + Duration::from_secs(2);
    let mut focus = [vec![], vec![]];
    let mut text = [vec![], vec![]];
    let mut shifted = Vec::new();
    let mut original_window_modifiers = Vec::new();
    while Instant::now() < until && focus.iter().any(|v| v.len() < 2) {
        driver.dispatch(Some(Duration::from_millis(20))).unwrap();
        for (i, k) in keys.iter().enumerate() {
            for plico_window::WindowEvent { seat, event, .. } in
                driver.events(*k).unwrap().0.drain(..)
            {
                match event {
                    UiEvent::Focus(on) => focus[i].push((seat, on)),
                    UiEvent::TextInput(value) => text[i].push((seat, value)),
                    UiEvent::ModifiersChanged(mods) if i == 0 => {
                        original_window_modifiers.push((seat, mods))
                    }
                    UiEvent::ModifiersChanged(mods) if mods.shift() => {
                        shifted.push((i, seat, "modifiers"))
                    }
                    UiEvent::Key(key)
                        if key.phase == plico_renderer::KeyPhase::Down
                            && key.key == "A"
                            && key.modifiers.shift() =>
                    {
                        shifted.push((i, seat, "key"))
                    }
                    _ => {}
                }
            }
        }
    }
    // Once both keyboards leave, their old windows cannot use either seat's clipboard.
    for key in keys {
        assert!(driver.state.windows[&key].selection.current().is_none());
        assert!(!driver.state.windows[&key].metrics.focused);
    }

    let state = &mut driver.state;
    let first = state.devices[0].clipboard.clone();
    let second = state.devices[1].clipboard.clone();
    let router = state.windows[&keys[0]].selection.clone();
    state.devices[0].keyboard_enter(&mut state.windows, Some(keys[0]), 24);
    assert!(state.windows[&keys[0]].metrics.focused);
    state.devices[1].keyboard_enter(&mut state.windows, Some(keys[0]), 25);
    assert!(std::rc::Rc::ptr_eq(&router.current().unwrap(), &second));
    {
        let _first_event = router.for_event(Some(&first));
        assert!(std::rc::Rc::ptr_eq(&router.current().unwrap(), &first));
        let _removed_seat_event = router.for_event(None);
        assert!(router.current().is_none());
    }
    assert!(std::rc::Rc::ptr_eq(&router.current().unwrap(), &second));
    state.devices[1].keyboard_leave(&mut state.windows);
    assert!(std::rc::Rc::ptr_eq(&router.current().unwrap(), &first));
    assert!(state.windows[&keys[0]].metrics.focused);
    state.devices[0].keyboard_leave(&mut state.windows);
    assert!(router.current().is_none());
    assert!(!state.windows[&keys[0]].metrics.focused);
    drop(stop);
    worker.join().unwrap();
    assert_eq!(
        focus,
        [vec![(0, true), (1, false)], vec![(0, true), (0, false)]]
    );
    assert_eq!(shifted, [(1, 0, "modifiers"), (1, 0, "key")]);
    use plico::Modifiers;
    assert_eq!(
        original_window_modifiers,
        [
            (1, Modifiers::ALT),
            (0, Modifiers::SHIFT),
            (0, Modifiers::ALT),
            (1, Modifiers::empty()),
            (1, Modifiers::empty()),
        ]
    );
    assert_eq!(
        text,
        [
            vec![
                (1, "a".to_string()),
                (1, "é".to_string()),
                (1, "©".to_string())
            ],
            vec![(0, "A".to_string())]
        ]
    );
}

#[test]
fn configure_preserves_floating_size_and_tracks_fixed_window_hints() {
    use plico_renderer::WindowResizeEdges as Sides;
    use sctk::reexports::csd_frame::DecorationsFrame;
    use xdg_toplevel::State::{Activated, Fullscreen, Maximized, TiledLeft, TiledRight};
    let (server, socket) = UnixStream::pair().unwrap();
    type Configure = ((i32, i32), Option<xdg_toplevel::State>, (i32, i32));
    let (send, recv) = mpsc::channel::<Configure>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut server = SeatServer::default();
        let mut serial = 1;
        loop {
            display.dispatch_clients(&mut server).unwrap();
            if let (Some(surface), Some(toplevel)) = (&server.xdg_surface, &server.xdg_toplevel) {
                match recv.try_recv() {
                    Ok(((width, height), state, bounds)) => {
                        let states = state
                            .map(|state| u32::from(state).to_ne_bytes().to_vec())
                            .unwrap_or_default();
                        toplevel.configure_bounds(bounds.0, bounds.1);
                        toplevel.configure(width, height, states);
                        surface.configure(serial);
                        serial += 1;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => break,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            display.flush_clients().unwrap();
            thread::sleep(Duration::from_millis(1));
        }
        (
            server.size_hints,
            server.window_mode_requests,
            server.input_regions,
        )
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver
        .open(
            key,
            WindowOptions::new()
                .initial_inner_size(300, 210)
                .min_inner_size(180, 120)
                .max_inner_size(420, 350)
                .decorations(false)
                .resize_edges(plico_renderer::WindowResizeEdges::empty()),
        )
        .unwrap();
    let configure_with_bounds =
        |driver: &mut WaylandLoop, size: (i32, i32), state, bounds: (i32, i32), expected| {
            send.send((size, state, bounds)).unwrap();
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                driver.dispatch(Some(Duration::from_millis(25))).unwrap();
                let w = &driver.state.windows[&key];
                if let Some(c) = &w.configure {
                    let (width, height) = c.new_size;
                    if (
                        width.map_or(0, |v| v.get() as i32),
                        height.map_or(0, |v| v.get() as i32),
                    ) == size
                        && c.suggested_bounds
                            == (bounds != (0, 0)).then_some((bounds.0 as u32, bounds.1 as u32))
                    {
                        assert_eq!(
                            (w.metrics.logical_width, w.metrics.logical_height),
                            expected
                        );
                        break;
                    }
                }
                assert!(
                    Instant::now() < deadline,
                    "configure {size:?} did not apply"
                );
            }
        };
    let configure = |driver: &mut WaylandLoop, size, state, expected| {
        configure_with_bounds(driver, size, state, (0, 0), expected);
    };
    configure(&mut driver, (0, 0), None, (300, 210));
    configure(&mut driver, (320, 210), Some(Activated), (320, 210));
    assert!(!driver.state.windows[&key].metrics.focused);
    configure(&mut driver, (500, 80), None, (420, 120));
    assert_eq!(driver.windowed_size(key), Some((420, 120)));
    assert!(driver.resize(key, 360, 220));
    // No dispatch or configure between opposite commands.
    driver.command(key, WindowCommand::SetMaximized(true));
    assert!(driver.window_mode(key).unwrap().maximized);
    assert!(!driver.state.windows[&key].metrics.maximized);
    driver.command(key, WindowCommand::ToggleMaximized);
    assert!(!driver.window_mode(key).unwrap().maximized);
    driver.command(key, WindowCommand::ToggleFullscreen);
    assert!(driver.window_mode(key).unwrap().fullscreen);
    driver.command(key, WindowCommand::ToggleFullscreen);
    assert!(!driver.window_mode(key).unwrap().fullscreen);
    driver.sync_outputs().unwrap();
    configure_with_bounds(
        &mut driver,
        (900, 620),
        Some(Maximized),
        (260, 170),
        (900, 620),
    );
    assert_eq!(driver.windowed_size(key), Some((360, 220)));
    assert!(driver.window_mode(key).unwrap().maximized);
    driver.command(key, WindowCommand::ToggleMaximized);
    assert!(!driver.window_mode(key).unwrap().maximized);
    driver.sync_outputs().unwrap();
    // The compositor processed this request without changing its configuration.
    assert!(driver.window_mode(key).unwrap().maximized);
    configure(&mut driver, (920, 680), Some(Fullscreen), (920, 680));
    assert!(driver.window_mode(key).unwrap().fullscreen);
    driver.command(key, WindowCommand::ToggleFullscreen);
    driver.sync_outputs().unwrap();
    configure(&mut driver, (450, 620), Some(TiledLeft), (450, 620));
    assert_eq!(driver.state.windows[&key].metrics.tiled_edges, Sides::LEFT);
    assert!(!driver.resize(key, 400, 240));
    assert_eq!(driver.windowed_size(key), Some((360, 220)));
    configure(&mut driver, (0, 0), None, (360, 220));
    configure(&mut driver, (380, 0), None, (380, 220));
    configure(&mut driver, (920, 680), Some(Fullscreen), (920, 680));
    configure(&mut driver, (0, 0), None, (380, 220));
    configure_with_bounds(&mut driver, (0, 0), None, (260, 0), (260, 220));
    assert_eq!(driver.windowed_size(key), Some((380, 220)));
    configure_with_bounds(&mut driver, (0, 0), None, (100, 170), (180, 170));
    configure_with_bounds(&mut driver, (370, 0), None, (100, 170), (370, 170));
    configure(&mut driver, (0, 0), None, (370, 220));
    driver.remove(key);
    driver
        .open(
            key,
            WindowOptions::new()
                .initial_inner_size(300, 210)
                .decorations(false)
                .linux_csd(true)
                .has_shadow(false)
                .corner_radius(24),
        )
        .unwrap();
    configure(&mut driver, (0, 0), None, (300, 210));
    let window = &driver.state.windows[&key];
    assert!(window.frame.is_none(), "requested shadow suppression");
    assert_eq!(
        window.grips.len(),
        4,
        "transparent edges must remain resizable"
    );
    configure(&mut driver, (400, 240), Some(TiledLeft), (400, 240));
    assert_eq!(driver.state.windows[&key].grips.len(), 3);
    configure(&mut driver, (410, 240), Some(TiledRight), (410, 240));
    assert_eq!(driver.state.windows[&key].metrics.tiled_edges, Sides::RIGHT);
    assert_eq!(driver.state.windows[&key].grips.len(), 3);
    configure(&mut driver, (0, 0), None, (300, 210));
    assert!(driver.state.windows[&key].metrics.tiled_edges.is_empty());
    assert_eq!(driver.state.windows[&key].grips.len(), 4);
    driver.remove(key);
    driver
        .open(
            key,
            WindowOptions::new()
                .initial_inner_size(300, 210)
                .decorations(false)
                .linux_csd(true)
                .has_shadow(true),
        )
        .unwrap();
    configure(&mut driver, (0, 0), None, (300, 210));
    assert!(driver.state.windows[&key].frame.is_some());
    configure(&mut driver, (410, 240), Some(TiledRight), (410, 240));
    assert!(driver.state.windows[&key].frame.is_none());
    assert_eq!(driver.state.windows[&key].grips.len(), 3);
    configure(&mut driver, (0, 0), None, (300, 210));
    assert!(driver.state.windows[&key].frame.is_some());
    assert!(driver.state.windows[&key].grips.is_empty());
    driver.remove(key);
    driver
        .open(
            key,
            WindowOptions::new()
                .initial_inner_size(300, 210)
                .decorations(true)
                .linux_csd(true)
                .input_mode(plico_renderer::WindowInputMode::Passthrough),
        )
        .unwrap();
    configure(&mut driver, (0, 0), None, (300, 210));
    for decorations in [true, false, true] {
        driver.command(key, WindowCommand::SetDecorations(decorations));
        let window = &driver.state.windows[&key];
        assert!(window.frame.is_none());
        assert!(window.grips.is_empty());
        assert_eq!(window.options.decorations, decorations);
    }
    driver.remove(key);
    driver
        .open(
            key,
            WindowOptions::new()
                .initial_inner_size(300, 210)
                .maximized(true)
                .max_inner_size(420, 350)
                .resizable(false),
        )
        .unwrap();
    assert!(driver.window_mode(key).unwrap().maximized);
    driver.command(key, WindowCommand::ToggleMaximized);
    assert!(!driver.window_mode(key).unwrap().maximized);
    driver.conn.roundtrip().unwrap();
    configure(&mut driver, (0, 0), None, (300, 210));
    assert!(driver.resize(key, 460, 270));
    assert_eq!(driver.windowed_size(key), Some((420, 270)));
    let (outer_w, outer_h) = driver.state.windows[&key]
        .frame
        .as_ref()
        .unwrap()
        .add_borders(420, 270);
    assert!(outer_h > 270);
    // A configure with the old frame size can arrive before updated hints
    // take effect. The declared fixed client size stays authoritative.
    configure(&mut driver, (300, 210), None, (420, 270));
    driver.conn.roundtrip().unwrap();
    drop(send);
    let (hints, modes, input_regions) = worker.join().unwrap();
    assert_eq!(input_regions, 1);
    assert!(hints.ends_with(&[
        (true, outer_w as i32, outer_h as i32),
        (false, outer_w as i32, outer_h as i32),
    ]));
    assert_eq!(
        modes,
        [
            WindowCommand::SetMaximized(true),
            WindowCommand::SetMaximized(false),
            WindowCommand::SetFullscreen(true),
            WindowCommand::SetFullscreen(false),
            WindowCommand::SetMaximized(false),
            WindowCommand::SetFullscreen(false),
            WindowCommand::SetMaximized(true),
            WindowCommand::SetMaximized(false),
        ]
    );
}

#[test]
fn floating_overlay_uses_a_toplevel_when_layer_shell_is_unavailable() {
    let (server, socket) = UnixStream::pair().unwrap();
    let (stop, rx) = mpsc::channel::<()>();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut dh = display.handle();
        advertise(&dh);
        dh.insert_client(server, Arc::new(())).unwrap();
        let mut server = SeatServer::default();
        while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(Duration::from_millis(1)) {
            display.dispatch_clients(&mut server).unwrap();
            display.flush_clients().unwrap();
        }
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, WindowOptions::floating_overlay()).unwrap();
    assert!(driver.state.windows[&key].surface.role.window().is_some());
    drop(stop);
    worker.join().unwrap();
}
