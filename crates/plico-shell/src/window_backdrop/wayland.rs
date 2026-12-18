//! KWin translates the blur region by the server-side titlebar offset.
//! winit 0.31 beta 4 sends an i32::MAX rectangle, which overflows during
//! that translation on KWin 6.3. Use surface-local coordinates for CSD so
//! the compositor never blurs the transparent resize margin or shadow.

use std::sync::Arc;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry,
        wl_surface::WlSurface,
    },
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

wayland_client::delegate_noop!(Registry: WlCompositor);
wayland_client::delegate_noop!(Registry: WlRegion);

pub(crate) struct Blur {
    compositor: WlCompositor,
    queue: QueueHandle<Registry>,
    bounds: Option<([i32; 2], i32, u32)>,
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
    let compositor = globals.bind::<WlCompositor, _, _>(&qh, 1..=1, ());
    globals.destroy();
    let Ok(manager) = manager else {
        // Let winit negotiate ext-background-effect-v1 on other compositors.
        window.set_blur(true);
        return None;
    };
    let compositor = compositor.ok()?;
    let blur = manager.create(&surface, &qh, ());
    Some(Blur {
        compositor,
        queue: qh,
        bounds: None,
        blur,
        manager,
        surface,
        _connection: conn,
        _window: window.clone(),
    })
}

impl Blur {
    pub(super) fn sync_frame(&mut self, size: [i32; 2], inset: i32, radius: u32) {
        let bounds = if inset > 0 {
            (size, inset, radius)
        } else {
            ([0; 2], 0, 0)
        };
        if self.bounds == Some(bounds) {
            return;
        }
        self.bounds = Some(bounds);
        if inset > 0 {
            let region = self.compositor.create_region(&self.queue, ());
            frame_region(size, inset, radius, |x, y, w, h| region.add(x, y, w, h));
            self.blur.set_region(Some(&region));
            self.blur.commit();
            region.destroy();
        } else {
            self.blur.set_region(None);
            self.blur.commit();
        }
    }
}

use plico_renderer::corner_shape::frame_region;

#[cfg(test)]
mod tests {
    #[test]
    fn blur_region_excludes_csd_shadow_and_rounded_corners() {
        let mut rects = Vec::new();
        super::frame_region([1228, 828], 14, 16, |x, y, w, h| rects.push((x, y, w, h)));
        assert!(
            rects
                .iter()
                .all(|&(x, y, w, h)| x >= 14 && y >= 14 && x + w <= 1214 && y + h <= 814)
        );
        let contains = |px, py| {
            rects
                .iter()
                .any(|&(x, y, w, h)| (x..x + w).contains(&px) && (y..y + h).contains(&py))
        };
        assert!(!contains(14, 14) && !contains(1213, 813));
        assert!(
            contains(614, 14) && contains(14, 414) && contains(1213, 414) && contains(614, 813)
        );
    }
}
