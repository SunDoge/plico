//! Probe the real AppKit event pump without configuring a Metal surface.
#[cfg(target_os = "macos")]
fn main() -> Result<(), snafu::Whatever> {
    use plico_renderer::{
        ImeEvent, ImeState, PointerPhase, UiEvent, WindowCommand, WindowOptions,
        platform::initial_window_resource_key,
    };
    use plico_window::Driver;
    use plico_window_appkit::AppKitLoop;
    use std::time::{Duration, Instant};

    let mut driver = AppKitLoop::connect()?;
    let key = initial_window_resource_key(0);
    driver.open(
        key,
        WindowOptions::new()
            .title("AppKit · click, type or resize")
            .initial_inner_size(640, 360),
    )?;
    assert!(driver.raw_handle(key).is_some());

    let wake = driver.wake();
    let (ready, notification) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        if ready.send(()).is_ok() {
            wake();
        }
    });
    let mut deadline = Some(Instant::now() + Duration::from_secs(5));
    let mut previous = None;
    let mut clicks = 0;
    let mut ime = ImeState {
        client_id: 1,
        cursor_area: [20., 20., 22., 40.],
        surrounding_text: String::new(),
        surrounding_cursor: 0,
        surrounding_anchor: 0,
        selection_utf16: 0..0,
        selection_reversed: false,
        marked_range_utf16: None,
        purpose: Default::default(),
        multiline: false,
        completion: false,
        spellcheck: false,
    };
    // This is a disposable input probe. It prints typed text to the terminal.
    while let Some((metrics, events)) = driver.poll_window(key, Some(ime.clone())) {
        if previous != Some(metrics) {
            println!("Window {metrics:?}");
            previous = Some(metrics);
        }
        for entry in events.0 {
            println!("{:?}", entry.event);
            match entry.event {
                UiEvent::Pointer(p) if p.phase == PointerPhase::Down => {
                    clicks += 1;
                    driver.command(
                        key,
                        WindowCommand::SetTitle(format!("AppKit · {clicks} clicks")),
                    );
                }
                UiEvent::Ime(ImeEvent::Commit(s)) => {
                    ime.surrounding_text.push_str(&s);
                    ime.surrounding_cursor = ime.surrounding_text.len();
                    ime.surrounding_anchor = ime.surrounding_cursor;
                    let end = ime.surrounding_text.encode_utf16().count();
                    ime.selection_utf16 = end..end;
                }
                _ => {}
            }
        }
        if let Some(until) = deadline {
            let remaining = until.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                snafu::whatever!("AppKit did not process the worker notification in time");
            }
            if notification.try_recv().is_ok() {
                deadline = None;
                assert!(driver.resize(key, 720, 400));
                println!("Worker notification received, requested 720 × 400");
                continue;
            }
            driver.dispatch(Some(remaining))?;
        } else {
            driver.dispatch(None)?;
        }
    }
    driver.remove(key);
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This example requires macOS.");
}
