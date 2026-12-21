use super::*;
use plico_renderer::{PointerPhase, platform::initial_window_resource_key as key};
use plico_tree::prelude::{TreeSource, TreeView, Ui, button, column, component, text_input};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;

#[derive(Default)]
struct View {
    clicks: u32,
    name: String,
}
impl TreeView for View {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().padding(12.).gap(8.).show(ui, |ui| {
            text_input("Name", &mut self.name).show(ui);
            if button("Click").primary().show(ui).clicked() {
                self.clicks += 1;
            }
        });
    }
}

#[test]
fn signed_pointer_coordinates() {
    let p = input::point(0xfff6_fffeu32 as isize);
    assert_eq!((p.x, p.y), (-2, -10));
}

#[test]
#[ignore = "requires a Windows desktop"]
fn lifecycle_input_and_wake() {
    let mut d = Win32Loop::connect().unwrap();
    let k = key(0);
    let options = WindowOptions::new()
        .title("Plico test")
        .initial_inner_size(420, 240);
    d.open(k, options.clone()).unwrap();
    assert!(d.open(k, options.clone()).is_err());
    let h = d.windows[&k].hwnd();
    assert!(d.monitor_size(k).is_some());
    assert!(matches!(d.raw_handle(k), Some(RawWindowHandle::Win32(_))));
    d.open_modal(key(1), k, options.clone()).unwrap();
    assert_eq!(unsafe { IsWindowEnabled(h) }, 0);
    assert!(d.open_modal(key(2), k, options.clone()).is_err());
    d.remove(key(1));
    assert_ne!(unsafe { IsWindowEnabled(h) }, 0);
    d.popup(key(2), k, options, [0, 0], false).unwrap();
    let child = d.windows[&key(2)].hwnd();
    assert!(d.resize(k, 560, 330));
    d.events(k).unwrap().0.clear();
    assert_eq!(d.windowed_size(k), Some((560, 330)));
    d.command(k, WindowCommand::SetFullscreen(true));
    d.events(k).unwrap();
    assert!(d.window_mode(k).unwrap().fullscreen);
    d.command(k, WindowCommand::SetFullscreen(false));
    d.events(k).unwrap();
    assert!(!d.window_mode(k).unwrap().fullscreen);
    // SAFETY: synchronous messages to our own UI thread.
    unsafe {
        SendMessageW(h, WM_LBUTTONDOWN, 1, 0x00090008);
        SendMessageW(h, WM_LBUTTONUP, 0, 0x00090008);
        for unit in "你🦀".encode_utf16() {
            SendMessageW(h, WM_CHAR, unit.into(), 0);
        }
    }
    let events = &d.events(k).unwrap().0;
    let text: String = events
        .iter()
        .filter_map(|e| match &e.event {
            UiEvent::TextInput(s) => Some(s.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "你🦀");
    let buttons: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.event {
            UiEvent::Pointer(p) if p.button.is_some() => Some((p.phase, p.buttons)),
            _ => None,
        })
        .collect();
    assert_eq!(buttons, [(PointerPhase::Down, 1), (PointerPhase::Up, 0)]);
    d.remove(k);
    assert!(d.windows.is_empty());
    assert_eq!(unsafe { IsWindow(h) }, 0);
    assert_eq!(unsafe { IsWindow(child) }, 0);
    d.dispatch(Some(Duration::ZERO)).unwrap();
    let wake = d.wake();
    let done = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        wake();
    });
    let start = std::time::Instant::now();
    d.dispatch(Some(Duration::from_secs(3))).unwrap();
    assert!(start.elapsed() < Duration::from_secs(2));
    done.join().unwrap();
}

#[test]
#[ignore = "requires Windows desktop and a GPU or software Vulkan"]
fn tree_presents_interacts_and_resizes() {
    let mut d = Win32Loop::connect().unwrap();
    let k = key(0);
    d.open(k, WindowOptions::new().initial_inner_size(420, 240))
        .unwrap();
    let h = d.windows[&k].hwnd();
    let mut view = TreeSource::new(View::default());
    let draw = |d: &mut Win32Loop, v: &mut TreeSource<View>| {
        d.dispatch(Some(Duration::from_millis(10))).unwrap();
        let mut source = v as &mut dyn FrameSource;
        assert!(!d.tick(k, &mut source).unwrap());
    };
    draw(&mut d, &mut view);
    assert_ne!(unsafe { IsWindowVisible(h) }, 0);
    let scale = d.windows[&k].metrics.scale_factor;
    let click = |y: f64| {
        let p = ((y * scale) as isize) << 16 | (40. * scale) as isize;
        unsafe {
            SendMessageW(h, WM_MOUSEMOVE, 0, p);
            SendMessageW(h, WM_LBUTTONDOWN, 1, p);
            SendMessageW(h, WM_LBUTTONUP, 0, p);
        }
    };
    click(28.);
    draw(&mut d, &mut view);
    for u in "Plico".encode_utf16() {
        unsafe {
            SendMessageW(h, WM_CHAR, u.into(), 0);
        }
    }
    draw(&mut d, &mut view);
    assert_eq!(view.view().name, "Plico");
    click(72.);
    draw(&mut d, &mut view);
    assert_eq!(view.view().clicks, 1);
    d.command(k, WindowCommand::SetFullscreen(true));
    draw(&mut d, &mut view);
    assert!(d.window_mode(k).unwrap().fullscreen);
    d.command(k, WindowCommand::SetFullscreen(false));
    draw(&mut d, &mut view);
    assert_ne!(unsafe { IsWindowVisible(h) }, 0);
    assert_eq!(d.windowed_size(k), Some((420, 240)));
    for (width, height) in [(560, 330), (320, 180), (420, 240)] {
        assert!(d.resize(k, width, height));
        draw(&mut d, &mut view);
        assert_eq!(d.windowed_size(k), Some((width, height)));
        let (size, pixels) = d.capture(k).unwrap();
        assert_eq!(size, d.windows[&k].surface.size());
        assert_eq!(pixels.len(), size[0] as usize * size[1] as usize * 4);
        let (rgba, _) = pixels.as_chunks::<4>();
        assert!(rgba.iter().any(|p| p != &rgba[0]));
    }
    unsafe {
        SendMessageW(h, WM_CLOSE, 0, 0);
    }
    assert!(d.tick(k, &mut (&mut view as &mut dyn FrameSource)).unwrap());
    d.remove(k);
    assert_eq!(unsafe { IsWindow(h) }, 0);
}

#[test]
#[ignore = "requires Windows 11 with DirectComposition"]
fn custom_caption_resize_presents_before_command_returns() {
    let mut driver = Win32Loop::connect().unwrap();
    let k = key(0);
    driver
        .open(
            k,
            WindowOptions::new()
                .decorations(false)
                .background(plico_renderer::platform::WindowBackground::Blurred)
                .initial_inner_size(480, 320),
        )
        .unwrap();
    let mut view = TreeSource::new(View::default());
    let mut source = &mut view as &mut dyn FrameSource;
    assert!(!driver.tick(k, &mut source).unwrap());
    let initial = driver.capture(k).unwrap().0;
    for maximized in [true, false, true, false] {
        driver
            .command_with_hosts(k, WindowCommand::ToggleMaximized, &mut (k, &mut source))
            .unwrap();
        // No intervening dispatch or tick to repair a stale presentation.
        let window = &driver.windows[&k];
        assert_eq!(window.previous.unwrap().maximized, maximized);
        let client = window.surface.size();
        assert_eq!(driver.capture(k).unwrap().0, client);
        assert_eq!(client != initial, maximized);
    }
    driver.remove(k);
}

#[test]
#[ignore = "requires a Windows 11 22H2+ desktop with DWM"]
fn native_acrylic_accepts_a_direct_composition_window() {
    let mut driver = Win32Loop::connect().unwrap();
    driver
        .open(
            key(0),
            WindowOptions::new().background(plico_renderer::platform::WindowBackground::Blurred),
        )
        .unwrap();
    let surface = &driver.windows[&key(0)].surface;
    let handle = surface.window_handle().unwrap();
    let mut backdrop = crate::Backdrop::install(
        handle,
        plico_renderer::platform::WindowBackground::Blurred,
        true,
        360,
    )
    .unwrap();
    assert_eq!(backdrop.extension(), -1);
    for height in [360, 480] {
        backdrop.sync(handle, false, height);
        assert_eq!(backdrop.extension(), height as i32);
    }
}

#[test]
#[ignore = "requires a Windows desktop"]
fn resize_ticks_cover_tracking_and_maximize_transitions() {
    let mut driver = Win32Loop::connect().unwrap();
    driver.open(key(0), WindowOptions::new()).unwrap();
    let hwnd = driver.windows[&key(0)].hwnd();
    let mut count = 0;
    plico_window::nested::during(
        &mut |id, _| {
            assert_eq!(id, hwnd as usize);
            count += 1;
        },
        || {
            // SAFETY: synchronous messages to the window owned by this thread.
            unsafe {
                SendMessageW(hwnd, WM_ENTERSIZEMOVE, 0, 0);
                SendMessageW(hwnd, WM_TIMER, window::TRACK_TIMER, 0);
                SendMessageW(hwnd, WM_SIZE, 0, 0);
                SendMessageW(hwnd, WM_EXITSIZEMOVE, 0, 0);
                SendMessageW(hwnd, WM_SIZE, SIZE_MAXIMIZED as usize, 0);
                SendMessageW(hwnd, WM_SIZE, SIZE_MAXIMIZED as usize, 0);
                SendMessageW(hwnd, WM_SIZE, SIZE_RESTORED as usize, 0);
                SendMessageW(hwnd, WM_TIMER, window::TRACK_TIMER, 0);
            }
        },
    );
    assert_eq!(count, 4);
    let mut clock = clock::Clock::default();
    let mut slot = clock::Subscription::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let wake: WakeCallback = Arc::new(move || {
        let _ = tx.send(());
    });
    let frame = &driver.windows[&key(0)].frame;
    slot.update(&mut clock, true, Some(120_000), frame, &wake);
    rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(slot.gate(false), FrameGate::DisplayTick);
    slot.consume();
    assert_eq!(slot.gate(false), FrameGate::Open);
    assert_eq!(slot.gate(true), FrameGate::Hidden);
    driver.remove(key(0));
}

#[test]
#[ignore = "requires a Windows desktop"]
fn frameless_maximize_respects_taskbar_and_restores() {
    let mut driver = Win32Loop::connect().unwrap();
    let k = key(0);
    driver
        .open(
            k,
            WindowOptions::new()
                .decorations(false)
                .initial_inner_size(480, 320),
        )
        .unwrap();
    let hwnd = driver.windows[&k].hwnd();
    let bounds = |hwnd| {
        let mut r = RECT::default();
        // SAFETY: this driver owns the live HWND on the calling thread.
        assert_ne!(unsafe { GetWindowRect(hwnd, &mut r) }, 0);
        [r.left, r.top, r.right, r.bottom]
    };
    // SAFETY: show the test window without requiring GPU presentation.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
    }
    let initial = bounds(hwnd);
    let monitor = driver.windows[&k].monitor().unwrap().monitorInfo;
    let work = monitor.rcWork;
    let full = monitor.rcMonitor;
    driver.command(k, WindowCommand::ToggleMaximized);
    assert_eq!(bounds(hwnd), [work.left, work.top, work.right, work.bottom]);
    driver.command(k, WindowCommand::ToggleMaximized);
    assert_eq!(bounds(hwnd), initial);
    driver.command(k, WindowCommand::SetFullscreen(true));
    assert_eq!(bounds(hwnd), [full.left, full.top, full.right, full.bottom]);
    driver.command(k, WindowCommand::SetFullscreen(false));
    assert_eq!(bounds(hwnd), initial);
    driver.remove(k);

    driver
        .open(k, WindowOptions::new().decorations(false).maximized(true))
        .unwrap();
    let hwnd = driver.windows[&k].hwnd();
    let work = driver.windows[&k].monitor().unwrap().monitorInfo.rcWork;
    assert_eq!(bounds(hwnd), [work.left, work.top, work.right, work.bottom]);
    driver.remove(k);
}

#[test]
#[ignore = "requires a Windows desktop"]
fn centered_window_fits_the_work_area() {
    let mut driver = Win32Loop::connect().unwrap();
    let k = key(0);
    driver
        .open(
            k,
            WindowOptions::new()
                .decorations(false)
                .centered(true)
                .initial_inner_size(640, 16000),
        )
        .unwrap();
    let window = &driver.windows[&k];
    let work = window.monitor().unwrap().monitorInfo.rcWork;
    let mut actual = RECT::default();
    // SAFETY: the test owns the window and passes a writable rectangle.
    assert_ne!(unsafe { GetWindowRect(window.hwnd(), &mut actual) }, 0);
    assert_eq!((actual.top, actual.bottom), (work.top, work.bottom));
    assert!((actual.left - work.left - (work.right - actual.right)).abs() <= 1);
}
