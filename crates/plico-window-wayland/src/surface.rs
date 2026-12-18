use super::{State, WindowMetrics};
use dpi::PhysicalSize;
use plico_wgpu::SurfaceHost;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WaylandDisplayHandle,
    WaylandWindowHandle, WindowHandle,
};
use sctk::{
    compositor::{CompositorHandler, CompositorState, Region},
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    shell::{
        WaylandSurface,
        xdg::window::{Window, WindowConfigure, WindowHandler},
    },
};
use smithay_client_toolkit as sctk;
use std::{
    ptr::NonNull,
    sync::{Arc, Mutex},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    globals::GlobalList,
    protocol::{
        wl_callback::{self, WlCallback},
        wl_output::{Transform, WlOutput},
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};

type Queue = QueueHandle<State>;

pub(super) enum Role {
    Window(Window),
    Popup(sctk::shell::xdg::popup::Popup),
    Layer(sctk::shell::wlr_layer::LayerSurface),
}
impl Role {
    pub fn wl_surface(&self) -> &WlSurface {
        match self {
            Self::Window(w) => w.wl_surface(),
            Self::Popup(p) => p.wl_surface(),
            Self::Layer(layer) => layer.wl_surface(),
        }
    }
    pub fn window(&self) -> Option<&Window> {
        if let Self::Window(w) = self {
            Some(w)
        } else {
            None
        }
    }
}

pub(super) struct Surface {
    pub role: Role,
    conn: Connection,
    globals: Arc<GlobalList>,
    compositor: Arc<CompositorState>,
    queue: Queue,
    geometry: Mutex<BufferGeometry>,
    viewport: Option<WpViewport>,
    viewporter: Option<WpViewporter>,
    fractional: Option<WpFractionalScaleV1>,
}

#[derive(Default)]
struct BufferGeometry {
    metrics: WindowMetrics,
    sent_logical: Option<(i32, i32)>,
    sent_physical: Option<(u32, u32)>,
    sent_scale: Option<i32>,
    frame_callback: Option<WlCallback>,
}

pub(super) fn buffer_size(width: u32, height: u32, scale: f64) -> Option<[u32; 2]> {
    let size = [width, height].map(|n| (f64::from(n) * scale).round().max(1.) as u32);
    // wp_viewport's source rectangle uses signed 24.8 fixed-point values.
    size.iter().all(|&n| n <= 0x7fffff).then_some(size)
}

impl Surface {
    pub fn new(
        conn: Connection,
        window: Role,
        compositor: Arc<CompositorState>,
        globals: &Arc<GlobalList>,
        qh: &Queue,
    ) -> Self {
        let viewporter = globals.bind::<WpViewporter, _, _>(qh, 1..=1, ()).ok();
        let viewport = viewporter
            .as_ref()
            .map(|m| m.get_viewport(window.wl_surface(), qh, ()));
        let fractional = viewport.as_ref().and_then(|_| {
            let manager = globals
                .bind::<WpFractionalScaleManagerV1, _, _>(qh, 1..=1, ())
                .ok()?;
            let scale = manager.get_fractional_scale(window.wl_surface(), qh, ());
            manager.destroy();
            Some(scale)
        });
        Self {
            role: window,
            conn,
            globals: globals.clone(),
            compositor,
            queue: qh.clone(),
            geometry: Mutex::default(),
            viewport,
            viewporter,
            fractional,
        }
    }

    pub fn child_viewport(&self, surface: &WlSurface) -> Option<WpViewport> {
        self.viewporter
            .as_ref()
            .map(|m| m.get_viewport(surface, &self.queue, ()))
    }
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn uses_output_scale(&self) -> bool {
        let version = self.role.wl_surface().version();
        version < 6 && (version >= 3 || self.viewport.is_some())
    }

    pub fn request_tick(&self) {
        let wl = self.role.wl_surface();
        self.geometry.lock().unwrap().frame_callback = Some(wl.frame(&self.queue, wl.clone()));
        wl.commit();
    }

    pub fn frame_pending(&self) -> bool {
        self.geometry.lock().unwrap().frame_callback.is_some()
    }

    fn reset_frame_callback(&self) {
        self.geometry.lock().unwrap().frame_callback = None;
    }

    pub fn update(&self, m: &mut WindowMetrics) -> Result<(), snafu::Whatever> {
        let Some([width, height]) = buffer_size(m.logical_width, m.logical_height, m.scale_factor)
        else {
            snafu::whatever!("Window exceeds Wayland fixed-point range");
        };
        m.physical_width = width;
        m.physical_height = height;
        self.geometry.lock().unwrap().metrics = *m;
        Ok(())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        if let Some(scale) = self.fractional.take() {
            scale.destroy();
        }
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
        if let Some(manager) = self.viewporter.take() {
            manager.destroy();
        }
    }
}

impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let ptr = NonNull::new(self.role.wl_surface().id().as_ptr().cast())
            .ok_or(HandleError::Unavailable)?;
        // SAFETY: Surface owns the xdg window and its wl_surface throughout the borrow.
        Ok(unsafe { WindowHandle::borrow_raw(WaylandWindowHandle::new(ptr).into()) })
    }
}
impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let ptr = NonNull::new(self.conn.backend().display_ptr().cast())
            .ok_or(HandleError::Unavailable)?;
        // SAFETY: the connection keeps the wl_display alive for this borrow.
        Ok(unsafe { DisplayHandle::borrow_raw(WaylandDisplayHandle::new(ptr).into()) })
    }
}

impl SurfaceHost for Surface {
    fn wayland_surface(&self) -> Option<(&Connection, &GlobalList, &WlSurface)> {
        Some((&self.conn, &self.globals, self.role.wl_surface()))
    }

    fn surface_size(&self) -> PhysicalSize<u32> {
        let m = self.geometry.lock().unwrap().metrics;
        PhysicalSize::new(m.physical_width, m.physical_height)
    }
    fn scale_factor(&self) -> f64 {
        self.geometry.lock().unwrap().metrics.scale_factor
    }
    fn show(&self) {}
    fn set_opaque(&self, opaque: bool) {
        let wl = self.role.wl_surface();
        if !opaque {
            wl.set_opaque_region(None);
            return;
        }
        if let Ok(region) = Region::new(self.compositor.as_ref()) {
            // Wayland clips the hint to the current buffer, including resizes.
            region.add(0, 0, i32::MAX, i32::MAX);
            wl.set_opaque_region(Some(region.wl_region()));
        }
    }
    fn supports_buffer_crop(&self) -> bool {
        self.viewport.is_some()
    }
    fn pre_present_notify(&self) {
        let wl = self.role.wl_surface();
        let mut geometry = self.geometry.lock().unwrap();
        let m = geometry.metrics;
        // Both protocols keep their state across commits. Scale-only updates
        // change the source rectangle without resending the logical size.
        if let Some(vp) = &self.viewport {
            let logical = (m.logical_width as i32, m.logical_height as i32);
            if geometry.sent_logical != Some(logical) {
                vp.set_destination(logical.0, logical.1);
                geometry.sent_logical = Some(logical);
            }
            let physical = (m.physical_width, m.physical_height);
            if geometry.sent_physical != Some(physical) {
                vp.set_source(0., 0., physical.0.into(), physical.1.into());
                geometry.sent_physical = Some(physical);
            }
        } else if wl.version() >= 3 {
            let scale = m.scale_factor as i32;
            if geometry.sent_scale != Some(scale) {
                wl.set_buffer_scale(scale);
                geometry.sent_scale = Some(scale);
            }
        }
        geometry.frame_callback = Some(wl.frame(&self.queue, wl.clone()));
    }
}

impl Dispatch<WlCallback, WlSurface> for State {
    fn event(
        state: &mut Self,
        callback: &WlCallback,
        _: wl_callback::Event,
        surface: &WlSurface,
        _: &Connection,
        _: &Queue,
    ) {
        if let Some(window) = state.window(surface) {
            let mut geometry = window.surface.geometry.lock().unwrap();
            geometry
                .frame_callback
                .take_if(|pending| pending == callback);
        }
    }
}

wayland_client::delegate_noop!(State: ignore WpViewporter);
wayland_client::delegate_noop!(State: ignore WpViewport);
wayland_client::delegate_noop!(State: ignore WpFractionalScaleManagerV1);
impl Dispatch<WpFractionalScaleV1, ()> for State {
    fn event(
        state: &mut Self,
        scale_object: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &Queue,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && scale != 0
            && let Some(w) = state
                .windows
                .values_mut()
                .find(|w| w.surface.fractional.as_ref() == Some(scale_object))
        {
            w.fractional_preferred = true;
            w.metrics.scale_factor = f64::from(scale) / 120.;
        }
    }
}
impl WindowHandler for State {
    fn request_close(&mut self, _: &Connection, _: &Queue, window: &Window) {
        if let Some(w) = self.window(window.wl_surface()) {
            w.close = true;
        }
    }
    fn configure(
        &mut self,
        _: &Connection,
        qh: &Queue,
        window: &Window,
        c: WindowConfigure,
        _: u32,
    ) {
        let Some(key) = self.owner(window.wl_surface()) else {
            return;
        };
        let w = self.windows.get_mut(&key).unwrap();
        w.metrics.maximized = c.is_maximized();
        w.metrics.fullscreen = c.is_fullscreen();
        use plico_renderer::WindowResizeEdges as Sides;
        let mut tiled = Sides::empty();
        tiled.set(Sides::LEFT, c.is_tiled_left());
        tiled.set(Sides::RIGHT, c.is_tiled_right());
        tiled.set(Sides::TOP, c.is_tiled_top());
        tiled.set(Sides::BOTTOM, c.is_tiled_bottom());
        w.metrics.tiled_edges = tiled;
        // The activated state styles decorations; wl_keyboard controls focus.
        w.configure_decorations(qh, &c, &self.shm, &self.compositor, self.sub.as_ref());
        let suspended = c
            .state
            .contains(sctk::reexports::csd_frame::WindowState::SUSPENDED);
        if w.metrics.occluded && !suspended {
            // Resume rendering even if the compositor still owes us a callback.
            w.surface.reset_frame_callback();
            w.dirty = true;
        }
        w.metrics.occluded = suspended;
        w.configure = Some(c);
        w.configured = true;
    }
}
impl CompositorHandler for State {
    fn scale_factor_changed(&mut self, conn: &Connection, _: &Queue, s: &WlSurface, scale: i32) {
        if let Some(w) = self.window(s) {
            // The fractional object may exist before the compositor sends its
            // first preference. Keep the integer scale for the initial frame.
            // Older SCTK surface data can retain a removed output until the
            // compositor sends leave, so use only live output info for v1–v5.
            if !w.fractional_preferred && s.version() >= 6 {
                w.metrics.scale_factor = scale.max(1).into();
            }
        } else {
            for seat in &mut self.devices {
                seat.input.rescale_cursor(conn, s, &self.shm, scale);
            }
        }
    }
    fn frame(&mut self, _: &Connection, _: &Queue, _: &WlSurface, _: u32) {}
    fn transform_changed(&mut self, _: &Connection, _: &Queue, _: &WlSurface, _: Transform) {}
    fn surface_enter(&mut self, conn: &Connection, _: &Queue, surface: &WlSurface, _: &WlOutput) {
        if let Some(key) = self.owner(surface)
            && let Some(window) = self.windows.get_mut(&key)
        {
            window.update_monitor(&self.output, None);
        } else if surface.version() < 6 {
            for seat in &mut self.devices {
                seat.input.refresh_legacy_cursor(
                    conn,
                    &self.shm,
                    &self.output,
                    Some(surface),
                    None,
                );
            }
        }
    }
    fn surface_leave(
        &mut self,
        conn: &Connection,
        queue: &Queue,
        surface: &WlSurface,
        output: &WlOutput,
    ) {
        self.surface_enter(conn, queue, surface, output);
    }
}
impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output
    }
    fn new_output(&mut self, conn: &Connection, queue: &Queue, output: WlOutput) {
        self.update_output(conn, queue, output);
    }
    fn update_output(&mut self, conn: &Connection, _: &Queue, _: WlOutput) {
        for window in self.windows.values_mut() {
            window.update_monitor(&self.output, None);
        }
        for seat in &mut self.devices {
            seat.input
                .refresh_legacy_cursor(conn, &self.shm, &self.output, None, None);
        }
    }
    fn output_destroyed(&mut self, conn: &Connection, _: &Queue, output: WlOutput) {
        for window in self.windows.values_mut() {
            window.update_monitor(&self.output, Some(&output));
        }
        for seat in &mut self.devices {
            seat.input
                .refresh_legacy_cursor(conn, &self.shm, &self.output, None, Some(&output));
        }
    }
}
impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    sctk::registry_handlers![OutputState, super::input::SeatRegistry];
}
sctk::delegate_registry!(State);
sctk::delegate_dispatch2!(State);

impl sctk::shm::ShmHandler for State {
    fn shm_state(&mut self) -> &mut sctk::shm::Shm {
        &mut self.shm
    }
}
