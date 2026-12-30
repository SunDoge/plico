use super::{Emit, SessionEvent};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::RemoteDesktop::{
            NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
            WTSUnRegisterSessionNotification,
        },
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, PBT_APMSUSPEND, WINDOW_EX_STYLE, WM_POWERBROADCAST,
                WM_WTSSESSION_CHANGE, WS_OVERLAPPED, WTS_SESSION_LOCK,
            },
        },
    },
    core::w,
};

pub(super) fn idle() -> Option<std::time::Duration> {
    use windows::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: The initialized structure lives throughout the call. Both tick
    // counts use the same wrapping 32-bit millisecond clock.
    unsafe {
        GetLastInputInfo(&mut info).as_bool().then(|| {
            std::time::Duration::from_millis(GetTickCount().wrapping_sub(info.dwTime).into())
        })
    }
}

pub(in crate::desktop) struct Monitor {
    window: HWND,
    // The native subclass holds a pointer into this stable allocation.
    _emit: Box<Emit>,
}

impl Monitor {
    pub(in crate::desktop) fn start(emit: Emit) -> Result<Self, String> {
        // SAFETY: Created on the owning event-loop thread as an invisible top-
        // level window so it receives both session messages and power broadcasts.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Plico desktop session monitor"),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .map_err(|error| error.to_string())?;
        let monitor = Self {
            window,
            _emit: Box::new(emit),
        };
        // SAFETY: The subclass is removed and the window is destroyed on this
        // thread before the boxed callback is freed.
        unsafe {
            if !SetWindowSubclass(
                window,
                Some(window_message),
                1,
                (&*monitor._emit) as *const Emit as usize,
            )
            .as_bool()
            {
                return Err("could not install the session window callback".into());
            }
            WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION)
                .map_err(|error| error.to_string())?;
        }
        Ok(monitor)
    }
}

unsafe extern "system" fn window_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    context: usize,
) -> LRESULT {
    let event = match (message, wparam.0 as u32) {
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => Some(SessionEvent::ScreenLocked),
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => Some(SessionEvent::Suspending),
        _ => None,
    };
    if let Some(event) = event {
        // SAFETY: The installed subclass outlives no part of its boxed state.
        unsafe { (&*(context as *const Emit))(event) };
    }
    // SAFETY: This is the original message received by the subclass callback.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        // SAFETY: This monitor owns the window, subclass and WTS registration
        // on this thread. The callback remains alive until destruction returns.
        unsafe {
            let _ = WTSUnRegisterSessionNotification(self.window);
            let _ = RemoveWindowSubclass(self.window, Some(window_message), 1);
            let _ = DestroyWindow(self.window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{Arc, mpsc},
        time::{Duration, Instant},
    };
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};

    #[test]
    #[ignore = "requires an interactive Windows session; press Win+L during the test"]
    fn windows_session_lock_reaches_hidden_monitor() {
        let (events, receive) = mpsc::channel();
        let _monitor = Monitor::start(Arc::new(move |event| {
            let _ = events.send(event);
        }))
        .unwrap();
        println!("Press Win+L, then sign back in to view the result.");
        let deadline = Instant::now() + Duration::from_secs(45);
        let mut message = MSG::default();
        while Instant::now() < deadline {
            // SAFETY: This thread owns the monitor window and its message queue.
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            if receive.try_recv() == Ok(SessionEvent::ScreenLocked) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("No Windows session-lock notification received");
    }
}
