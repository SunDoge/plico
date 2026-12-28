use super::*;

#[test]
fn touching_the_title_then_releasing_over_close_does_not_close_the_window() {
    exercise(false);
}

#[test]
fn clicking_the_title_then_releasing_over_close_does_not_close_the_window() {
    exercise(true);
}

fn exercise(mouse: bool) {
    let (sent, receive) = mpsc::channel();
    let (mut driver, worker) =
        spawn_compositor(move |mut display, mut handle, server, requests| {
            advertise(&handle);
            connect_seat_v5(&mut handle, server);
            let mut state = SeatServer::with_capability(if mouse {
                wl_seat::Capability::Pointer
            } else {
                wl_seat::Capability::Touch
            });
            let mut configured = false;
            loop {
                display.dispatch_clients(&mut state).unwrap();
                if !configured && let Some(xdg) = &state.xdg_surface {
                    xdg.configure(10);
                    configured = true;
                }
                display.flush_clients().unwrap();
                match requests.recv_timeout(Duration::from_millis(1)) {
                    Ok(drag) => {
                        // Adwaita creates the overlapping header after the four borders.
                        let header = &state.grips[4];
                        if let Some(pointer) = &state.pointer {
                            pointer.enter(31, header, 150., 17.);
                            pointer.frame();
                        }
                        // Try every button slot because the desktop can choose the order and side.
                        for (i, x) in [17., 47., 77., 225., 255., 285.].into_iter().enumerate() {
                            let serial = (i * 2 + 20) as u32;
                            let time = (i * 500 + if drag { 20 } else { 4000 }) as u32;
                            let start = if drag { 150. } else { x };
                            if let Some(pointer) = &state.pointer {
                                use wl_pointer::ButtonState::{Pressed, Released};
                                pointer.motion(time, start, 17.);
                                pointer.button(serial, time, 272, Pressed);
                                pointer.frame();
                                if drag {
                                    pointer.motion(time + 1, x, 17.);
                                }
                                pointer.button(serial + 1, time + 2, 272, Released);
                                pointer.frame();
                            } else {
                                let touch = &state.touches[0];
                                touch.down(serial, time, header, 1, start, 17.);
                                touch.frame();
                                if drag {
                                    touch.motion(time + 1, 1, x, 17.);
                                }
                                touch.up(serial + 1, time + 2, 1);
                                touch.frame();
                            }
                        }
                        display.flush_clients().unwrap();
                        sent.send(()).unwrap();
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver
        .open(key, WindowOptions::new().initial_inner_size(300, 210))
        .unwrap();
    driver.wait_configured(key);
    driver.sync_outputs().unwrap();

    for (drag, closed) in [(true, false), (false, true)] {
        worker.send(drag);
        receive.recv_timeout(Duration::from_secs(2)).unwrap();
        driver.sync_outputs().unwrap();
        assert_eq!(driver.state.windows[&key].close, closed);
    }
    worker.finish();
}
