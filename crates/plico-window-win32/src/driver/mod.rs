//! Win32 message pump and wgpu host. Like MyGO internal/windows/app.go,
//! the owning thread dispatches native messages for every window. A callback
//! can tick during system tracking only while the outer pump lends its hosts.

mod clock;
mod drag;
mod ime;
mod input;
mod pointer;
mod settings;
mod surface;
mod window;

use plico_renderer::{
    FrameSource, TextContext, UiEvent, WakeCallback, WindowCommand, WindowMetrics, WindowOptions,
};
use plico_window::{Driver, Host, Key, Present, WindowEvents, WindowFrame, WindowMode};
use plico_window::{FrameDemand, FrameGate};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use snafu::{OptionExt, ResultExt, Whatever};
use std::{
    collections::HashMap,
    ptr::{null, null_mut},
    rc::Rc,
    sync::Arc,
    time::Duration,
};
use window::{Inbox, Window};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Threading::*,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

struct Signal(std::os::windows::io::OwnedHandle);
impl Signal {
    fn handle(&self) -> HANDLE {
        use std::os::windows::io::AsRawHandle;
        self.0.as_raw_handle()
    }
}

/// Construct and pump on the UI thread. The wake callback can cross threads.
pub struct Win32Loop {
    windows: HashMap<Key, Window>,
    clock: clock::Clock,
    idle: settings::DisplayIdle,
    signal: Arc<Signal>,
    wake: WakeCallback,
}

/// Run one native window on the calling thread. Handles window commands.
/// Use Win32Loop directly for multi-window or custom effect handling.
pub fn run_source(source: impl FrameSource, options: WindowOptions) -> Result<(), Whatever> {
    plico_window::run_single(Win32Loop::connect()?, source, options, "Win32")
}

impl Win32Loop {
    pub fn connect() -> Result<Self, Whatever> {
        use std::os::windows::io::FromRawHandle;
        window::register()?;
        // SAFETY: unnamed auto-reset event, no borrowed security descriptor.
        let raw = unsafe { CreateEventW(null(), 0, 0, null()) };
        if raw.is_null() {
            snafu::whatever!("CreateEventW: {}", std::io::Error::last_os_error());
        }
        // SAFETY: CreateEventW transfers a unique handle to the caller.
        let signal = Arc::new(Signal(unsafe {
            std::os::windows::io::OwnedHandle::from_raw_handle(raw)
        }));
        let event = signal.clone();
        let wake = Arc::new(move || {
            // SAFETY: the closure owns a reference keeping the event live.
            unsafe {
                SetEvent(event.handle());
            }
        });
        Ok(Self {
            clock: Default::default(),
            idle: Default::default(),
            windows: HashMap::new(),
            signal,
            wake,
        })
    }

    fn create(
        &mut self,
        key: Key,
        options: WindowOptions,
        parent: Option<Key>,
        popup: Option<([i32; 2], bool)>,
    ) -> Result<(), Whatever> {
        if self.windows.contains_key(&key) {
            snafu::whatever!("Duplicate Win32 window key");
        }
        let owner = match parent {
            Some(k) => self
                .windows
                .get(&k)
                .whatever_context("Missing Win32 owner")?
                .hwnd(),
            None => null_mut(),
        };
        let w = Window::create(key, options.normalized(), owner, popup)?;
        self.windows.insert(key, w);
        Ok(())
    }
}

impl Driver for Win32Loop {
    fn frame(&self, key: Key) -> Option<&plico_window::WindowFrame> {
        Some(&self.windows.get(&key)?.frame)
    }
    fn wake(&self) -> WakeCallback {
        self.wake.clone()
    }
    fn open(&mut self, k: Key, o: WindowOptions) -> Result<(), Whatever> {
        self.create(k, o, None, None)
    }
    fn open_modal(&mut self, k: Key, owner: Key, o: WindowOptions) -> Result<(), Whatever> {
        self.create(k, o, Some(owner), None)
    }
    fn popup(
        &mut self,
        k: Key,
        owner: Key,
        o: WindowOptions,
        at: [i32; 2],
        rtl: bool,
    ) -> Result<Option<u32>, Whatever> {
        self.create(k, o, Some(owner), Some((at, rtl)))?;
        Ok(None)
    }
    fn remove(&mut self, k: Key) -> WindowEvents {
        let Some(mut w) = self.windows.remove(&k) else {
            return WindowEvents::default();
        };
        self.idle.update(&mut w.inhibit_idle, false);
        // Destroy owned swapchains before Windows destroys their HWNDs.
        let children: Vec<_> = self
            .windows
            .iter()
            .filter_map(|(&key, v)| (v.owner == w.hwnd()).then_some(key))
            .collect();
        for child in children {
            self.remove(child);
        }
        w.collect();
        std::mem::take(&mut w.events)
    }
    fn dispatch(&mut self, timeout: Option<Duration>) -> Result<(), Whatever> {
        if pump(&self.signal, timeout)? {
            self.quit();
        }
        Ok(())
    }
    fn dispatch_with_hosts(
        &mut self,
        timeout: Option<Duration>,
        hosts: &mut dyn plico_window::nested::Hosts,
    ) -> Result<(), Whatever> {
        let handle = self.signal.clone();
        let quit = plico_window::nested::pump(self, hosts, || pump(&handle, timeout))?;

        if quit {
            self.quit();
        }
        Ok(())
    }
    fn request_redraw(&mut self, k: Key) {
        if let Some(w) = self.windows.get_mut(&k) {
            w.dirty = true;
        }
    }
    fn command(&mut self, k: Key, c: WindowCommand) {
        if let Some(w) = self.windows.get_mut(&k) {
            w.command(c);
        }
    }
    fn command_with_hosts(
        &mut self,
        k: Key,
        cmd: WindowCommand,
        hosts: &mut dyn plico_window::nested::Hosts,
    ) -> Result<(), Whatever> {
        let Some(hwnd) = self.windows.get(&k).map(Window::hwnd) else {
            return Ok(());
        };
        let maximize = match cmd {
            WindowCommand::SetMaximized(value) => value,
            // SAFETY: the window belongs to this thread.
            WindowCommand::ToggleMaximized => unsafe { IsZoomed(hwnd) == 0 },
            other => {
                self.command(k, other);
                return Ok(());
            }
        };
        // ShowWindow sends WM_SIZE synchronously. Only capture the HWND so the
        // nested tick can borrow the driver without aliasing a Window borrow.
        plico_window::nested::pump(self, hosts, || {
            // SAFETY: the pump defers closure until this call returns.
            unsafe { ShowWindow(hwnd, if maximize { SW_MAXIMIZE } else { SW_RESTORE }) };
            Ok(false)
        })?;
        Ok(())
    }
    fn timeout(&self, k: Key, source: &dyn FrameSource) -> Option<Duration> {
        let w = self.windows.get(&k)?;
        if w.inbox.pending() || !w.events.is_empty() {
            return Some(Duration::ZERO);
        }
        let gate = w.clock.gate(w.metrics.occluded);
        w.frame.timeout(FrameDemand::new(source, w.dirty, gate))
    }
    fn tick(&mut self, k: Key, host: &mut dyn Host) -> Result<bool, Whatever> {
        let Some(w) = self.windows.get_mut(&k) else {
            return Ok(false);
        };
        if w.inbox.close.replace(false) {
            return Ok(true);
        }
        w.collect();
        w.dirty |= w.frame.maintain(host)?;
        let mut metrics = w.metrics;
        host.update_metrics(&mut metrics);
        if w.previous != Some(metrics) {
            w.previous = Some(metrics);
            host.dispatch(UiEvent::WindowMetrics(metrics));
            w.dirty = true;
        }
        use plico_renderer::{DropAction, DropFormat, NativeDragEvent as Drag};
        let mut accepted = None;
        let hwnd = w.hwnd();
        for mut e in w.events.0.drain(..) {
            let offer = match &mut e.event {
                UiEvent::NativeDrag(Drag::RequestDrop(o)) => Some(o.id),
                UiEvent::NativeDrag(Drag::Drop { id, drop }) if accepted.take() != Some(*id) => {
                    *drop = None;
                    None
                }
                _ => None,
            };
            if std::mem::take(&mut w.consume) && matches!(e.event, UiEvent::TextInput(_)) {
                continue;
            }
            host.source()
                .prepare_for_input(&mut w.frame.text, &e.event)
                .whatever_context("Prepare Win32 input")?;
            let key_down = matches!(&e.event, UiEvent::Key(key) if key.phase == plico_renderer::KeyPhase::Down);
            let r = match (e.stamp, e.event) {
                (plico_window::InputStamp::ImeClient(id), UiEvent::Ime(edit)) => {
                    if host.native_ime_state().is_none_or(|s| s.client_id != id) {
                        continue;
                    }
                    host.dispatch_ime(edit, id)
                }
                (_, event) => host.dispatch(event),
            };
            if let Some(id) = offer
                && r.native_drop.as_ref().is_some_and(|a| {
                    a.formats.contains(&DropFormat::UriList)
                        && a.actions.contains(&DropAction::Copy)
                })
            {
                accepted = Some(id);
            }
            if let Some(request) = r.start_native_drag {
                let outcome = drag::start(hwnd, &request);
                w.dirty |= host
                    .dispatch(UiEvent::NativeDrag(Drag::Finished {
                        id: request.id,
                        outcome,
                    }))
                    .request_redraw;
            }
            w.consume = key_down && r.consume_key_text;
            w.dirty |= r.request_redraw;
        }
        let mut commands = Vec::new();
        w.dirty |= host.poll(&mut commands);
        let gate = w.clock.gate(metrics.occluded);
        if w.frame
            .ready(FrameDemand::new(host.source(), w.dirty, gate))
        {
            w.clock.consume();
            let result = w.frame.draw(
                host,
                w.surface.clone(),
                w.options.background.requires_alpha(),
                metrics,
                &self.wake,
            )?;
            w.dirty = matches!(result, Present::Deferred);
            w.dirty |= host.poll(&mut commands);
        }
        w.clock.update(
            &mut self.clock,
            !metrics.occluded && host.source().has_anim(),
            host.refresh_millihertz(),
            &w.frame,
            &self.wake,
        );
        self.idle.update(
            &mut w.inhibit_idle,
            !metrics.occluded && host.source().inhibit_display_idle(),
        );
        w.sync_input(host);
        for command in commands {
            w.command(command);
        }
        Ok(w.inbox.close.replace(false) || host.exiting())
    }
    fn raw_handle(&self, k: Key) -> Option<RawWindowHandle> {
        Some(self.windows.get(&k)?.surface.window_handle().ok()?.as_raw())
    }
    fn keyboard_focused(&self, k: Key, _: Option<u32>) -> bool {
        self.windows.get(&k).is_some_and(|w| w.metrics.focused)
    }
    fn resize(&mut self, k: Key, width: u32, height: u32) -> bool {
        self.windows
            .get(&k)
            .is_some_and(|w| w.resize(width, height))
    }
    fn position(&mut self, k: Key, at: [i32; 2]) -> bool {
        self.windows.get(&k).is_some_and(|w| w.position(at))
    }
    fn windowed_size(&self, k: Key) -> Option<(u32, u32)> {
        Some(self.windows.get(&k)?.windowed)
    }
    fn window_mode(&self, k: Key) -> Option<WindowMode> {
        let m = self.windows.get(&k)?.metrics;
        Some(WindowMode {
            maximized: m.maximized,
            fullscreen: m.fullscreen,
        })
    }
    fn capture(&mut self, k: Key) -> Result<([u32; 2], Vec<u8>), String> {
        let w = self.windows.get_mut(&k).ok_or("Missing Win32 window")?;
        w.frame.capture(w.metrics)
    }
    fn events(&mut self, k: Key) -> Option<&mut WindowEvents> {
        let w = self.windows.get_mut(&k)?;
        w.collect();
        Some(&mut w.events)
    }
    fn surface_parent(&self, k: Key) -> Option<Arc<dyn plico_wgpu::SurfaceHost>> {
        Some(self.windows.get(&k)?.surface.clone())
    }
    fn windows_underlay(
        &mut self,
        k: Key,
        host: &mut dyn Host,
    ) -> Option<plico_wgpu::WindowsUnderlay> {
        let w = self.windows.get_mut(&k)?;
        let gpu = w
            .frame
            .prepare_surface(
                host,
                w.surface.clone(),
                w.options.background.requires_alpha(),
                &self.wake,
            )
            .ok()?;
        gpu.windows_underlay()
    }
    fn supports_display_idle_inhibition(&self) -> bool {
        true
    }
    fn supports_transparency(&self, k: Key) -> bool {
        self.windows
            .get(&k)
            .is_some_and(|w| w.frame.supports_transparency())
    }
    fn monitor_size(&self, k: Key) -> Option<[u32; 2]> {
        let r = self.windows.get(&k)?.monitor()?.monitorInfo.rcMonitor;
        Some([(r.right - r.left) as u32, (r.bottom - r.top) as u32])
    }
    fn monitor_refresh_millihertz(&self, k: Key) -> Option<u32> {
        let monitor = self.windows.get(&k)?.monitor()?;
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        // SAFETY: szDevice is NUL-terminated by GetMonitorInfoW.
        if unsafe {
            EnumDisplaySettingsW(monitor.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode)
        } == 0
            || mode.dmDisplayFrequency <= 1
        {
            return None;
        }
        mode.dmDisplayFrequency.checked_mul(1000)
    }
    fn place_top_right(&mut self, k: Key, margin: u32) -> bool {
        let Some(w) = self.windows.get(&k) else {
            return false;
        };
        let Some(info) = w.monitor() else {
            return false;
        };
        let work = info.monitorInfo.rcWork;
        let mut bounds = RECT::default();
        if unsafe { GetWindowRect(w.hwnd(), &mut bounds) } == 0 {
            return false;
        }
        let gap = (margin as f64 * w.surface.scale()).round() as i32;
        w.position([
            work.right
                .saturating_sub(bounds.right - bounds.left)
                .saturating_sub(gap)
                .max(work.left),
            work.top.saturating_add(gap),
        ])
    }
    fn text(&mut self, k: Key) -> Option<&mut TextContext> {
        Some(&mut self.windows.get_mut(&k)?.frame.text)
    }
}
impl Drop for Win32Loop {
    fn drop(&mut self) {
        while let Some(k) = self.windows.keys().next().copied() {
            self.remove(k);
        }
    }
}

#[cfg(test)]
mod tests;

fn pump(signal: &Signal, timeout: Option<Duration>) -> Result<bool, Whatever> {
    let mut quit = false;
    let ms = timeout.map_or(INFINITE, |d| {
        d.as_nanos().div_ceil(1_000_000).min((INFINITE - 1) as u128) as u32
    });
    // SAFETY: the single wait handle remains live; messages are dispatched
    // on their creating thread without holding any window-state borrow.
    unsafe {
        let result =
            MsgWaitForMultipleObjectsEx(1, &signal.handle(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        if result == WAIT_FAILED {
            snafu::whatever!("Wait for Win32 input: {}", std::io::Error::last_os_error());
        }
        let mut msg = MSG::default();
        for _ in 0..256 {
            if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                break;
            }
            if msg.message == WM_QUIT {
                quit = true;
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(quit)
}

impl Win32Loop {
    fn quit(&self) {
        for w in self.windows.values() {
            w.inbox.close.set(true);
        }
    }
}

impl plico_window::nested::Tracking for Win32Loop {
    fn tracking_key(&self, id: usize) -> Option<Key> {
        self.windows
            .iter()
            .find_map(|(&key, w)| (w.hwnd() as usize == id && !w.inbox.close.get()).then_some(key))
    }
    fn defer_close(&self, key: Key) {
        if let Some(w) = self.windows.get(&key) {
            w.inbox.close.set(true);
        }
    }
}
