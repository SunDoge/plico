//! KWin translates the blur region by the server-side titlebar offset.
//! winit 0.31 beta 4 sends an i32::MAX rectangle, which overflows during
//! that translation on KWin 6.3. An empty region means the whole client area
//! and follows resizes and fractional scale changes without further requests.

use std::sync::Arc;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_surface::WlSurface},
};
use wayland_protocols_plasma::blur::client::{
    org_kde_kwin_blur::OrgKdeKwinBlur, org_kde_kwin_blur_manager::OrgKdeKwinBlurManager,
};
use winit::window::Window;

struct Registry;

impl Dispatch<WlRegistry, GlobalListContents> for Registry {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
wayland_client::delegate_noop!(Registry: OrgKdeKwinBlurManager);
wayland_client::delegate_noop!(Registry: OrgKdeKwinBlur);

pub(crate) struct Blur {
    blur: OrgKdeKwinBlur,
    manager: OrgKdeKwinBlurManager,
    surface: WlSurface,
    // Drop proxies and the guest connection before their host.
    _connection: Connection,
    _window: Arc<dyn Window>,
}

impl Drop for Blur {
    fn drop(&mut self) {
        self.manager.unset(&self.surface);
        self.blur.release();
    }
}

pub(crate) fn install(window: &Arc<dyn Window>) -> Option<Blur> {
    let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
        return None;
    };
    let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: both pointers come from the same live winit window, retained
    // until after the borrowed display and surface proxies are dropped.
    let (backend, id) = unsafe {
        (
            Backend::from_foreign_display(display.display.as_ptr().cast()),
            ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()).ok()?,
        )
    };
    let conn = Connection::from_backend(backend);
    let surface = WlSurface::from_id(&conn, id).ok()?;
    let (globals, queue) = registry_queue_init::<Registry>(&conn).ok()?;
    let qh = queue.handle();
    let manager = globals.bind::<OrgKdeKwinBlurManager, _, _>(&qh, 1..=1, ());
    globals.destroy();
    let Ok(manager) = manager else {
        // Let winit negotiate ext-background-effect-v1 on other compositors.
        window.set_blur(true);
        return None;
    };
    let blur = manager.create(&surface, &qh, ());
    blur.set_region(None);
    blur.commit();
    Some(Blur {
        blur,
        manager,
        surface,
        _connection: conn,
        _window: window.clone(),
    })
}
