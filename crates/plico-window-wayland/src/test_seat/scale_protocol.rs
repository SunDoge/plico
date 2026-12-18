use super::*;
use plico_wgpu::SurfaceHost;
use wayland_protocols::wp::{
    fractional_scale::v1::server::{
        wp_fractional_scale_manager_v1::{
            Request as FractionalRequest, WpFractionalScaleManagerV1,
        },
        wp_fractional_scale_v1::WpFractionalScaleV1,
    },
    viewporter::server::{
        wp_viewport::{Request as ViewportRequest, WpViewport},
        wp_viewporter::{Request as ViewporterRequest, WpViewporter},
    },
};

pub(super) type Fractional = WpFractionalScaleV1;

globals!(advertise_fractional; WpFractionalScaleManagerV1 => 1);
globals!(advertise_viewport; WpViewporter => 1);

requests!(WpFractionalScaleManagerV1, |state, request, init| {
    if let FractionalRequest::GetFractionalScale { id, .. } = request {
        state.fractional_scale = Some(init.init(id, ()));
    }
});
requests!(WpViewporter, |_state, request, init| {
    if let ViewporterRequest::GetViewport { id, .. } = request {
        init.init(id, ());
    }
});
requests!(WpViewport, |state, request, _init| {
    match request {
        ViewportRequest::SetDestination { width, height } => {
            state.viewport_destinations.push((width, height));
        }
        ViewportRequest::SetSource { width, height, .. } => {
            state.viewport_sources.push((width, height));
        }
        _ => {}
    }
});
requests!(Fractional);

#[derive(Clone, Copy)]
enum Scale {
    Integer(i32),
    Fractional(u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Extensions {
    Fractional,
    NoViewport,
    OlderCompositor,
}

#[test]
fn integer_scaling_applies_until_the_first_fractional_preference() {
    exercise(
        Extensions::Fractional,
        &[
            (Scale::Integer(2), 2.),
            (Scale::Fractional(0), 2.),
            (Scale::Integer(3), 3.),
            (Scale::Fractional(210), 1.75),
            (Scale::Integer(4), 1.75),
        ],
    );
}

#[test]
fn without_viewporter_the_driver_uses_integer_buffer_scale() {
    exercise(
        Extensions::NoViewport,
        &[(Scale::Integer(2), 2.), (Scale::Integer(3), 3.)],
    );
}

#[test]
fn older_compositors_get_integer_scaling_from_output_events() {
    exercise(
        Extensions::OlderCompositor,
        &[(Scale::Integer(2), 2.), (Scale::Integer(3), 3.)],
    );
}

fn exercise(extensions: Extensions, steps: &[(Scale, f64)]) {
    let with_viewport = extensions == Extensions::Fractional;
    let legacy_output = extensions == Extensions::OlderCompositor;
    let (server, socket) = UnixStream::pair().unwrap();
    let (advance, events) = mpsc::channel();
    let (flushed, acknowledgements) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut display = Display::<SeatServer>::new().unwrap();
        let mut handle = display.handle();
        if legacy_output {
            advertise_shell(&handle);
            handle.create_global::<SeatServer, WlCompositor, _>(4, ());
            handle.create_global::<SeatServer, WlOutput, _>(3, false);
        } else {
            advertise(&handle);
            advertise_fractional(&handle);
        }
        if with_viewport {
            advertise_viewport(&handle);
        }
        handle.insert_client(server, Arc::new(())).unwrap();
        let mut state = SeatServer::default();
        let mut entered_output = false;
        loop {
            display.dispatch_clients(&mut state).unwrap();
            display.flush_clients().unwrap();
            match events.recv_timeout(Duration::from_millis(1)) {
                Ok(event) => {
                    match event {
                        Scale::Integer(scale) if legacy_output => {
                            let output = &state.outputs[0].1;
                            output.scale(scale);
                            output.done();
                            if !entered_output {
                                state.toplevels[0].enter(output);
                                entered_output = true;
                            }
                        }
                        Scale::Integer(scale) => state.toplevels[0].preferred_buffer_scale(scale),
                        Scale::Fractional(scale) => {
                            state
                                .fractional_scale
                                .as_ref()
                                .unwrap()
                                .preferred_scale(scale);
                        }
                    }
                    display.flush_clients().unwrap();
                    flushed.send(()).unwrap();
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        (
            state.fractional_scale.is_some(),
            state.cursor_scales,
            state.viewport_sources,
            state.viewport_destinations,
            state.frame_callbacks.len(),
        )
    });
    let mut driver =
        WaylandLoop::from_connection(Connection::from_socket(socket).unwrap()).unwrap();
    let key = plico_renderer::platform::initial_window_resource_key(0);
    assert!(
        driver
            .open(key, WindowOptions::new().initial_inner_size(u32::MAX, 201))
            .is_err()
    );
    assert!(!driver.state.windows.contains_key(&key));
    driver
        .open(key, WindowOptions::new().initial_inner_size(321, 201))
        .unwrap();
    driver.sync_outputs().unwrap();
    for &(event, expected) in steps {
        advance.send(event).unwrap();
        acknowledgements
            .recv_timeout(Duration::from_secs(2))
            .unwrap();
        driver.sync_outputs().unwrap();
        let window = driver.state.windows.get_mut(&key).unwrap();
        assert_eq!(window.metrics.scale_factor, expected);
        window.surface.update(&mut window.metrics).unwrap();
        assert_eq!(
            window.surface.surface_size().width,
            (321. * expected).round() as u32
        );
        assert_eq!(
            window.surface.surface_size().height,
            (201. * expected).round() as u32
        );
        window.surface.pre_present_notify();
        window.surface.pre_present_notify();
    }
    // This width fits at scale 1, but not on the current scaled output.
    assert!(!driver.resize(key, 0x7fffff, 201));
    assert_eq!(driver.windowed_size(key), Some((321, 201)));
    let window = driver.state.windows.get_mut(&key).unwrap();
    assert_eq!(window.surface.supports_buffer_crop(), with_viewport);
    window.metrics.logical_width = 323;
    window.metrics.logical_height = 203;
    window.surface.update(&mut window.metrics).unwrap();
    window.surface.pre_present_notify();
    window.surface.pre_present_notify();
    driver.sync_outputs().unwrap();
    drop(advance);
    let (fractional, buffer_scales, sources, destinations, frames) = worker.join().unwrap();
    assert_eq!(fractional, with_viewport);
    assert_eq!(frames, 2 * (steps.len() + 1));
    if with_viewport {
        assert_eq!(
            sources,
            [(642., 402.), (963., 603.), (562., 352.), (565., 355.)]
        );
        assert_eq!(destinations, [(321, 201), (323, 203)]);
        assert!(buffer_scales.is_empty());
    } else {
        assert_eq!(buffer_scales, [2, 3]);
        assert!(sources.is_empty());
        assert!(destinations.is_empty());
    }
}
