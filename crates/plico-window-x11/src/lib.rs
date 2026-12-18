//! Native X11 driver. The connection is shared by all windows and the Vulkan WSI.
#![cfg(target_os = "linux")]
mod input;
mod surface;
mod window;
use plico_renderer::{
    FrameSource, TextContext, UiEvent, WakeCallback, WindowCommand, WindowMetrics, WindowOptions,
};
use plico_window::{Driver, Host, Key, Present, WindowEvents, WindowFrame};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rustix::event::{PollFd, PollFlags, poll};
use snafu::{ResultExt, Whatever};
use std::{
    collections::HashMap,
    os::fd::OwnedFd,
    sync::Arc,
    time::{Duration, Instant},
};
use surface::Surface;
use x11rb::{
    connection::Connection, protocol::xproto::*, wrapper::ConnectionExt as _,
    xcb_ffi::XCBConnection,
};
use xkbcommon::xkb;

pub struct X11Loop {
    conn: Arc<XCBConnection>,
    screen: usize,
    atoms: window::Atoms,
    windows: HashMap<Key, Client>,
    keyboard: xkb::State,
    wake: WakeCallback,
    read: OwnedFd,
}
struct Client {
    render: WindowFrame,
    surface: Arc<Surface>,
    opts: WindowOptions,
    metrics: WindowMetrics,
    previous: Option<WindowMetrics>,
    events: plico_window::WindowEvents,
    close: bool,
    dirty: bool,
    popup: bool,
    buttons: u32,
    pointer: [i32; 2],
    next: Option<Instant>,
}
impl X11Loop {
    pub fn connect() -> Result<Self, Whatever> {
        let (conn, screen) = XCBConnection::connect(None).whatever_context("Open X11 display")?;
        let atoms = window::Atoms::new(&conn)
            .whatever_context("Request X11 atoms")?
            .reply()
            .whatever_context("Read X11 atoms")?;
        let keyboard = input::keyboard(&conn)?;
        let (read, write) = rustix::pipe::pipe_with(
            rustix::pipe::PipeFlags::CLOEXEC | rustix::pipe::PipeFlags::NONBLOCK,
        )
        .whatever_context("Create X11 wake pipe")?;
        let wake = Arc::new(move || {
            let _ = rustix::io::write(&write, &[1]);
        });
        Ok(Self {
            conn: Arc::new(conn),
            screen,
            atoms,
            windows: HashMap::new(),
            keyboard,
            wake,
            read,
        })
    }
    fn screen(&self) -> &Screen {
        &self.conn.setup().roots[self.screen]
    }
    fn drain(&mut self) -> Result<bool, Whatever> {
        let mut handled = false;
        for _ in 0..256 {
            let Some(event) = self
                .conn
                .poll_for_event()
                .whatever_context("Read X11 event")?
            else {
                break;
            };
            handled = true;
            self.event(event);
        }
        Ok(handled)
    }
}
impl Driver for X11Loop {
    fn wake(&self) -> WakeCallback {
        self.wake.clone()
    }
    fn open(&mut self, key: Key, opts: WindowOptions) -> Result<(), Whatever> {
        self.create(key, opts, None)
    }
    fn popup(
        &mut self,
        key: Key,
        owner: Key,
        opts: WindowOptions,
        at: [i32; 2],
        rtl: bool,
    ) -> Result<Option<u32>, Whatever> {
        self.create(key, opts, Some((owner, at, rtl)))?;
        Ok(None)
    }
    fn remove(&mut self, key: Key) -> WindowEvents {
        self.windows.remove(&key);
        WindowEvents::default()
    }
    fn dispatch(&mut self, timeout: Option<Duration>) -> Result<(), Whatever> {
        self.conn.flush().whatever_context("Flush X11 requests")?;
        let queued = self.drain()?;
        let timeout = if queued {
            Some(Duration::ZERO)
        } else {
            timeout
        }
        .and_then(|d| d.try_into().ok());
        let mut fds = [
            PollFd::new(self.conn.as_ref(), PollFlags::IN),
            PollFd::new(&self.read, PollFlags::IN),
        ];
        match poll(&mut fds, timeout.as_ref()) {
            Err(rustix::io::Errno::INTR) => return Ok(()),
            result => {
                result.whatever_context("Wait for X11 events")?;
            }
        }
        if fds[1].revents().contains(PollFlags::IN) {
            let _ = rustix::io::read(&self.read, &mut [0; 4096]);
            for w in self.windows.values_mut() {
                w.dirty = true;
            }
        }
        if !queued {
            self.drain()?;
        }
        Ok(())
    }
    fn request_redraw(&mut self, key: Key) {
        if let Some(w) = self.windows.get_mut(&key) {
            w.dirty = true;
        }
    }
    fn command(&mut self, key: Key, cmd: WindowCommand) {
        let root = self.screen().root;
        if let Some(w) = self.windows.get_mut(&key) {
            w.command(cmd, root, &self.atoms);
        }
    }
    fn timeout(&self, key: Key, source: &dyn FrameSource) -> Option<Duration> {
        let w = self.windows.get(&key)?;
        if w.close || !w.events.is_empty() {
            return Some(Duration::ZERO);
        }
        let now = Instant::now();
        let next = if w.dirty {
            w.render.redraw_delay(now)
        } else if source.has_anim() {
            Some(w.next.unwrap_or(now).saturating_duration_since(now))
        } else {
            source
                .animation_deadline()
                .map(|t| t.saturating_duration_since(now))
        };
        next.into_iter().chain(w.render.maintenance()).min()
    }
    fn tick(&mut self, key: Key, host: &mut dyn Host) -> Result<bool, Whatever> {
        let Some(w) = self.windows.get_mut(&key) else {
            return Ok(false);
        };
        if std::mem::take(&mut w.close) {
            return Ok(true);
        }
        w.dirty |= w.render.maintain(host)?;
        host.update_metrics(&mut w.metrics);
        if w.previous != Some(w.metrics) {
            w.previous = Some(w.metrics);
            host.dispatch(UiEvent::WindowMetrics(w.metrics));
            w.dirty = true;
        }
        let mut consume = false;
        for plico_window::WindowEvent { event, .. } in w.events.0.drain(..) {
            if consume && matches!(event, UiEvent::TextInput(_)) {
                consume = false;
                continue;
            }
            host.source()
                .prepare_for_input(&mut w.render.text, &event)
                .whatever_context("Prepare X11 input")?;
            let r = host.dispatch(event);
            consume = r.consume_key_text;
            w.dirty |= r.request_redraw;
        }
        let mut commands = Vec::new();
        w.dirty |= host.poll(&mut commands);
        let now = Instant::now();
        let source = host.source();
        let animate = (source.has_anim() && w.next.is_none_or(|t| now >= t))
            || source.animation_deadline().is_some_and(|t| now >= t);
        if (w.dirty || animate) && w.render.redraw_delay(now) == Some(Duration::ZERO) {
            let result = w.render.draw(
                host,
                w.surface.clone(),
                w.opts.background.requires_alpha() || w.opts.linux_csd,
                w.metrics,
                &self.wake,
            )?;
            w.dirty = matches!(result, Present::Deferred);
            // FIFO regulates submitted frames. A skipped frame has no presentation wait.
            w.next = matches!(result, Present::Unchanged).then(|| now + Duration::from_millis(16));
            w.dirty |= host.poll(&mut commands);
        }
        for cmd in commands {
            self.command(key, cmd);
        }
        Ok(false)
    }
    fn text(&mut self, key: Key) -> Option<&mut TextContext> {
        Some(&mut self.windows.get_mut(&key)?.render.text)
    }
    fn events(&mut self, key: Key) -> Option<&mut plico_window::WindowEvents> {
        Some(&mut self.windows.get_mut(&key)?.events)
    }
    fn supports_transparency(&self, key: Key) -> bool {
        self.windows
            .get(&key)
            .is_some_and(|w| w.render.supports_transparency())
    }
    fn capture(&mut self, key: Key) -> Result<([u32; 2], Vec<u8>), String> {
        let w = self.windows.get_mut(&key).ok_or("Window unavailable")?;
        w.dirty = true;
        w.render.capture(w.metrics)
    }
    fn raw_handle(&self, key: Key) -> Option<RawWindowHandle> {
        Some(
            self.windows
                .get(&key)?
                .surface
                .window_handle()
                .ok()?
                .as_raw(),
        )
    }
    fn monitor_size(&self, key: Key) -> Option<[u32; 2]> {
        self.windows.get(&key)?;
        let s = self.screen();
        Some([s.width_in_pixels.into(), s.height_in_pixels.into()])
    }
    fn position(&mut self, key: Key, [x, y]: [i32; 2]) -> bool {
        let Some(w) = self.windows.get(&key) else {
            return false;
        };
        self.conn
            .configure_window(w.surface.id.get(), &ConfigureWindowAux::new().x(x).y(y))
            .is_ok()
    }
    fn resize(&mut self, key: Key, width: u32, height: u32) -> bool {
        let Some(w) = self.windows.get(&key) else {
            return false;
        };
        if !w.opts.resizable
            || w.metrics.maximized
            || w.metrics.fullscreen
            || width == 0
            || height == 0
        {
            return false;
        }
        let min = w.opts.min_inner_size.unwrap_or((1, 1));
        let max = w.opts.max_inner_size.unwrap_or((65535, 65535));
        let size = ConfigureWindowAux::new()
            .width(w.surface.pixels(width.clamp(min.0, max.0)))
            .height(w.surface.pixels(height.clamp(min.1, max.1)));
        self.conn
            .configure_window(w.surface.id.get(), &size)
            .is_ok()
    }
}
