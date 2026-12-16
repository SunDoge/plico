//! An interactive Win11 compositor check. The plate has black and white ends
//! and fine stripes in the middle. Acrylic must preserve broad contrast while
//! attenuating the stripes. A solid fallback and plain alpha fail separately.

#[derive(Debug)]
struct Sample {
    black: f64,
    white: f64,
    stripes: [f64; 16],
}

impl Sample {
    fn blurred(&self) -> bool {
        let contrast = self.white - self.black;
        let mean = self.stripes.iter().sum::<f64>() / self.stripes.len() as f64;
        let fine = self
            .stripes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|x| (x[0] - x[1]).abs())
            .sum::<f64>()
            / (self.stripes.len() / 2) as f64;
        contrast > 5.0
            && (mean - self.black) / contrast > 0.2
            && (mean - self.black) / contrast < 0.8
            && fine < contrast * 0.3
    }
}

#[test]
fn distinguishes_blur_from_clear_and_opaque() {
    let sample = |white, pair: [f64; 2]| Sample {
        black: 40.,
        white,
        stripes: std::array::from_fn(|i| pair[i % 2]),
    };
    assert!(sample(80., [59., 61.]).blurred());
    assert!(!sample(80., [40., 80.]).blurred());
    assert!(!sample(40., [40., 40.]).blurred());
    assert!(!sample(80., [40., 40.]).blurred());
}

#[cfg(windows)]
mod desktop {
    use super::Sample;
    use std::{
        process::Command,
        ptr::{null, null_mut},
        thread::sleep,
        time::Duration,
    };
    use windows_sys::{
        Win32::{
            Foundation::{HWND, POINT, RECT},
            Graphics::Gdi::{
                BLACKNESS, ClientToScreen, GetDC, GetPixel, PatBlt, ReleaseDC, UpdateWindow,
                WHITENESS,
            },
            UI::{
                HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
                WindowsAndMessaging::*,
            },
        },
        core::w,
    };

    fn foreground(pid: u32) -> Option<HWND> {
        let mut owner = 0;
        // SAFETY: only query the foreground HWND's process ID.
        unsafe {
            let hwnd = GetForegroundWindow();
            GetWindowThreadProcessId(hwnd, &mut owner);
            (owner == pid).then_some(hwnd)
        }
    }

    fn probe(pid: u32) -> Sample {
        let window = (0..150)
            .find_map(|_| {
                sleep(Duration::from_millis(100));
                foreground(pid)
            })
            .expect("keep the demo in the foreground");
        let mut area = RECT::default();
        let mut origin = POINT::default();
        // SAFETY: the test runs on its own thread, positions its own non-activating
        // plate directly below the demo, and reads only the demo's top strip.
        unsafe {
            assert_ne!(GetClientRect(window, &mut area), 0);
            assert_ne!(ClientToScreen(window, &mut origin), 0);
            let (width, height) = (area.right, area.bottom);
            assert!(width >= 360 && height >= 200);
            let plate = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                null(),
                WS_POPUP,
                origin.x,
                origin.y,
                width,
                height,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!plate.is_null());
            assert_ne!(
                SetWindowPos(
                    plate,
                    window,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE
                ),
                0
            );
            UpdateWindow(plate);
            let dc = GetDC(plate);
            assert!(!dc.is_null());
            let start = width / 2 - 72;
            assert_ne!(PatBlt(dc, 0, 0, width, height, BLACKNESS), 0);
            assert_ne!(
                PatBlt(dc, start + 72, 0, width - start - 72, height, WHITENESS),
                0
            );
            for i in 0..12 {
                assert_ne!(PatBlt(dc, start + i * 12, 0, 6, height, BLACKNESS), 0);
                assert_ne!(PatBlt(dc, start + i * 12 + 6, 0, 6, height, WHITENESS), 0);
            }
            ReleaseDC(plate, dc);
            sleep(Duration::from_millis(1200));
            assert_eq!(foreground(pid), Some(window));
            let screen = GetDC(null_mut());
            assert!(!screen.is_null());
            let luminance = |x| {
                let rgb = GetPixel(screen, origin.x + x, origin.y + height / 8);
                assert_ne!(rgb, u32::MAX);
                f64::from((rgb & 255) + ((rgb >> 8) & 255) + ((rgb >> 16) & 255)) / 3.
            };
            let sample = Sample {
                black: luminance(width / 8),
                white: luminance(width * 7 / 8),
                stripes: std::array::from_fn(|i| luminance(start + (i as i32 + 4) * 6 + 3)),
            };
            ReleaseDC(null_mut(), screen);
            DestroyWindow(plate);
            sample
        }
    }

    #[test]
    #[ignore = "requires an interactive Windows 11 desktop and window_glass.exe"]
    fn desktop_acrylic_filters_fine_detail() {
        let exe = std::env::current_exe().unwrap();
        let dir = exe.parent().unwrap();
        let demo = if dir.ends_with("deps") {
            dir.parent().unwrap().join("examples/window_glass.exe")
        } else {
            dir.join("window_glass.exe")
        };
        // SAFETY: set DPI awareness only on this test thread, restoring it after sampling.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let mut child = Command::new(demo).spawn().unwrap();
        let result = std::panic::catch_unwind(|| probe(child.id()));
        let _ = child.kill();
        let _ = child.wait();
        // SAFETY: restore the context returned on this thread.
        unsafe {
            SetThreadDpiAwarenessContext(previous);
        }
        let sample = result.unwrap();
        println!("Window glass {sample:?}");
        assert!(
            sample.blurred(),
            "check Windows transparency settings and DWM"
        );
    }
}
