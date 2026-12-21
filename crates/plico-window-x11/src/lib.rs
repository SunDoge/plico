//! Native X11 driver. The connection is shared by all windows and the Vulkan WSI.
#![cfg(target_os = "linux")]
mod cursor;
mod drag;
mod ime;
mod input;
mod monitor;
mod outgoing;
mod surface;
mod window;
use plico_renderer::{
    FrameSource, TextContext, UiEvent, WakeCallback, WindowCommand, WindowMetrics, WindowOptions,
};
use plico_window::{Driver, Host, Key, Present, WindowEvents, WindowFrame};
use plico_window::{FrameDemand, FrameGate};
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
    monitors: Vec<monitor::Monitor>,
    scale: f64,
    offer_id: i64,
    outgoing: Option<outgoing::Outgoing>,
    atoms: window::Atoms,
    windows: HashMap<Key, Client>,
    ime: Option<ime::Ime>,
    keyboard: xkb::State,
    cursors: cursor::Cursors,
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
    parent: plico_window::DialogParent,
    windowed: (u32, u32),
    popup: bool,
    incoming: Option<drag::Incoming>,
    cursor: Option<&'static str>,
    edge: Option<u32>,
    buttons: u32,
    pointer: [i32; 2],
    unmapped: bool,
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
        let resources = x11rb::resource_manager::new_from_default(&conn).unwrap_or_default();
        let scale = std::env::var("GDK_SCALE")
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|s| (1.0..=8.0).contains(s))
            .or_else(|| {
                resources
                    .get_string("Xft.dpi", "")?
                    .parse::<f64>()
                    .ok()
                    .map(|dpi| dpi / 96.)
                    .filter(|s| (1.0..=8.0).contains(s))
            })
            .unwrap_or(1.);
        let conn = Arc::new(conn);
        Ok(Self {
            monitors: monitor::query(&conn, screen),
            ime: ime::Ime::connect(conn.clone(), screen),
            scale,
            cursors: cursor::Cursors::new(&conn, screen, &resources),
            conn,
            screen,
            offer_id: 0,
            outgoing: None,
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
            self.drag_event(&event);
            if !self.filter_ime(&event) {
                self.incoming_event(&event);
                self.event(event);
            }
        }
        Ok(handled)
    }
}
impl Driver for X11Loop {
    fn frame(&self, key: Key) -> Option<&plico_window::WindowFrame> {
        Some(&self.windows.get(&key)?.render)
    }
    fn wake(&self) -> WakeCallback {
        self.wake.clone()
    }
    fn open(&mut self, key: Key, opts: WindowOptions) -> Result<(), Whatever> {
        self.create(key, opts, None, None)
    }
    fn open_modal(&mut self, key: Key, owner: Key, opts: WindowOptions) -> Result<(), Whatever> {
        let Some(owner) = self.windows.get(&owner) else {
            snafu::whatever!("Missing X11 dialog owner")
        };
        self.create(key, opts, None, Some(owner.surface.id.get()))
    }
    fn dialog_parent(&self, key: Key) -> Option<plico_window::DialogParent> {
        Some(self.windows.get(&key)?.parent.clone())
    }
    fn keyboard_focused(&self, key: Key, _: Option<u32>) -> bool {
        self.windows.get(&key).is_some_and(|w| w.metrics.focused)
    }
    fn windowed_size(&self, key: Key) -> Option<(u32, u32)> {
        Some(self.windows.get(&key)?.windowed)
    }
    fn window_mode(&self, key: Key) -> Option<plico_window::WindowMode> {
        let m = self.windows.get(&key)?.metrics;
        Some(plico_window::WindowMode {
            maximized: m.maximized,
            fullscreen: m.fullscreen,
        })
    }
    fn place_top_right(&mut self, key: Key, margin: u32) -> bool {
        let Some(w) = self.windows.get(&key) else {
            return false;
        };
        let gap = (margin as f64 * w.surface.scale).round() as i32;
        let monitor = self.monitor(w);
        self.position(
            key,
            [
                monitor.x + (monitor.width as i32 - w.metrics.physical_width as i32 - gap).max(0),
                monitor.y + gap,
            ],
        )
    }
    fn transparent_popups(&self) -> bool {
        // A depth-32 visual alone does not imply a compositing manager.
        // Its selection can change while the application is running.
        let screen = &self.conn.setup().roots[self.screen];
        if !screen
            .allowed_depths
            .iter()
            .any(|d| d.depth == 32 && d.visuals.iter().any(|v| v.class == VisualClass::TRUE_COLOR))
        {
            return false;
        }
        let name = format!("_NET_WM_CM_S{}", self.screen);
        self.conn
            .intern_atom(true, name.as_bytes())
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .filter(|atom| atom.atom != x11rb::NONE)
            .and_then(|atom| self.conn.get_selection_owner(atom.atom).ok())
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|selection| selection.owner != x11rb::NONE)
    }
    fn popup(
        &mut self,
        key: Key,
        owner: Key,
        opts: WindowOptions,
        at: [i32; 2],
        rtl: bool,
    ) -> Result<Option<u32>, Whatever> {
        self.create(key, opts, Some((owner, at, rtl)), None)?;
        Ok(None)
    }
    fn remove(&mut self, key: Key) -> WindowEvents {
        self.cancel_drag(key);
        let Some(mut w) = self.windows.remove(&key) else {
            return WindowEvents::default();
        };
        if let Some(ime) = &mut self.ime {
            let _ = ime.sync(w.surface.id.get(), 1., None);
        }
        w.parent.close();
        w.cancel_drop(&self.atoms);
        w.events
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
        if w.close || !w.events.is_empty() || w.previous != Some(w.metrics) {
            return Some(Duration::ZERO);
        }
        let now = Instant::now();
        let gate = if w.metrics.occluded {
            FrameGate::Hidden
        } else {
            FrameGate::Open
        };
        w.render
            .timeout(FrameDemand::new(source, w.dirty, gate))
            .into_iter()
            .chain(
                self.outgoing
                    .as_ref()
                    .and_then(|d| d.deadline)
                    .map(|t| t.saturating_duration_since(now)),
            )
            .chain(
                w.incoming
                    .as_ref()
                    .and_then(drag::Incoming::deadline)
                    .map(|t| t.saturating_duration_since(now)),
            )
            .min()
    }
    fn tick(&mut self, key: Key, host: &mut dyn Host) -> Result<bool, Whatever> {
        self.poll_drag();
        let Some(w) = self.windows.get_mut(&key) else {
            return Ok(false);
        };
        if std::mem::take(&mut w.close) {
            return Ok(true);
        }
        w.dirty |= w.render.maintain(host)?;
        host.update_metrics(&mut w.metrics);
        if w.previous != Some(w.metrics) {
            if w.previous
                .is_none_or(|old| old.occluded != w.metrics.occluded)
            {
                w.render.set_occluded(w.metrics.occluded);
            }
            w.previous = Some(w.metrics);
            host.dispatch(UiEvent::WindowMetrics(w.metrics));
            w.dirty = true;
        }
        if w.incoming
            .as_ref()
            .and_then(drag::Incoming::deadline)
            .is_some_and(|d| Instant::now() >= d)
        {
            w.cancel_drop(&self.atoms);
        }
        let mut consume = false;
        let xid = w.surface.id.get();
        let mut failed_drop = None;
        let mut outgoing = None;
        for plico_window::WindowEvent { event, stamp, .. } in w.events.0.drain(..) {
            if consume && matches!(event, UiEvent::TextInput(_)) {
                consume = false;
                continue;
            }
            host.source()
                .prepare_for_input(&mut w.render.text, &event)
                .whatever_context("Prepare X11 input")?;
            use plico_renderer::NativeDragEvent as Drag;
            let request = match &event {
                UiEvent::NativeDrag(Drag::Hover(offer)) => Some((offer.id, false)),
                UiEvent::NativeDrag(Drag::RequestDrop(offer)) => Some((offer.id, true)),
                _ => None,
            };
            let received = if let UiEvent::NativeDrag(Drag::Drop { id, drop: Some(_) }) = &event {
                Some(*id)
            } else {
                None
            };
            let r = if let (plico_window::InputStamp::ImeClient(client), UiEvent::Ime(edit)) =
                (stamp, &event)
            {
                if !host
                    .native_ime_state()
                    .is_some_and(|s| s.client_id == client)
                {
                    continue;
                }
                host.dispatch_ime(edit.clone(), client)
            } else {
                host.dispatch(event)
            };
            if let Some((id, dropped)) = request
                && !drag::respond(
                    &self.conn,
                    xid,
                    &self.atoms,
                    &mut w.incoming,
                    id,
                    dropped,
                    r.native_drop.unwrap_or_default(),
                )
                && dropped
            {
                failed_drop = Some(id);
            }
            if let Some(id) = received {
                drag::acknowledge(&self.conn, xid, &self.atoms, &mut w.incoming, id, r.handled);
            }
            consume = r.consume_key_text;
            outgoing = outgoing.or(r.start_native_drag);
            w.dirty |= r.request_redraw;
        }
        if let Some(id) = failed_drop {
            drag::acknowledge(&self.conn, xid, &self.atoms, &mut w.incoming, id, false);
            w.dirty |= host
                .dispatch(UiEvent::NativeDrag(plico_renderer::NativeDragEvent::Drop {
                    id,
                    drop: None,
                }))
                .request_redraw;
        }
        let mut commands = Vec::new();
        w.dirty |= host.poll(&mut commands);
        let gate = if w.metrics.occluded {
            FrameGate::Hidden
        } else {
            FrameGate::Open
        };
        if w.render
            .ready(FrameDemand::new(host.source(), w.dirty, gate))
        {
            let result = w.render.draw(
                host,
                w.surface.clone(),
                w.opts.background.requires_alpha() || w.opts.linux_csd,
                w.metrics,
                &self.wake,
            )?;
            w.dirty = matches!(result, Present::Deferred);
            w.dirty |= host.poll(&mut commands);
        }
        if let Some(ime) = &mut self.ime {
            let state = w.metrics.focused.then(|| host.native_ime_state()).flatten();
            if ime
                .sync(w.surface.id.get(), w.surface.scale, state)
                .is_err()
            {
                self.ime = None;
            }
        }
        self.cursors.sync(w, host.source().pointer_cursor());
        if let Some(request) = outgoing.or_else(|| host.source().take_native_drag()) {
            self.start_drag(key, request);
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
        let m = self.monitor(self.windows.get(&key)?);
        Some([m.width, m.height])
    }
    fn monitor_refresh_millihertz(&self, key: Key) -> Option<u32> {
        self.monitor(self.windows.get(&key)?).rate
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

#[cfg(test)]
mod tests;
