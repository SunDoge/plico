//! One manager per display, one effect per blurred surface.
use super::*;
use plico_platform::window::WindowBackground;
use wayland_client::{Dispatch, QueueHandle, WEnum, globals::GlobalList};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{
        Capability, Event, ExtBackgroundEffectManagerV1 as Manager,
    },
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1 as Effect,
};
wayland_client::delegate_noop!(State: Effect);

pub enum BlurManager {
    Kde(OrgKdeKwinBlurManager),
    Standard { proxy: Manager, supported: bool },
}
impl BlurManager {
    pub fn bind(globals: &GlobalList, qh: &QueueHandle<State>) -> Option<Self> {
        globals.bind(qh, 1..=1, ()).ok().map(Self::Kde).or_else(|| {
            globals
                .bind(qh, 1..=1, ())
                .ok()
                .map(|proxy| Self::Standard {
                    proxy,
                    supported: false,
                })
        })
    }
    pub fn create(&self, s: &WlSurface, qh: &QueueHandle<State>) -> Option<Blur> {
        match self {
            Self::Kde(m) => Some(Blur::Kde(m.create(s, qh, ()))),
            Self::Standard { proxy, supported } => {
                supported.then(|| Blur::Standard(proxy.get_background_effect(s, qh, ())))
            }
        }
    }
}
impl Drop for BlurManager {
    fn drop(&mut self) {
        if let Self::Standard { proxy, .. } = self {
            proxy.destroy();
        }
    }
}

impl Dispatch<Manager, ()> for State {
    fn event(
        state: &mut Self,
        manager: &Manager,
        event: Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let Event::Capabilities { flags } = event else {
            return;
        };
        let supported = match flags {
            WEnum::Value(flags) => flags.bits(),
            WEnum::Unknown(bits) => bits,
        } & Capability::Blur.bits()
            != 0;
        let Some(blur) = &mut state.blur else { return };
        let BlurManager::Standard {
            proxy,
            supported: previous,
        } = blur
        else {
            return;
        };
        if manager != proxy || *previous == supported {
            return;
        }
        *previous = supported;
        for window in state
            .windows
            .values_mut()
            .filter(|window| window.options.background == WindowBackground::Blurred)
        {
            window.blur = blur.create(window.surface.role.wl_surface(), qh);
            if window.configured {
                window.sync_regions(&state.compositor);
                window.dirty = true;
            }
        }
    }
}
pub enum Blur {
    Kde(OrgKdeKwinBlur),
    Standard(Effect),
}
impl Drop for Blur {
    fn drop(&mut self) {
        match self {
            Self::Kde(b) => b.release(),
            Self::Standard(b) => b.destroy(),
        }
    }
}
impl Toplevel {
    pub fn sync_regions(&self, compositor: &CompositorState) {
        let m = self.metrics;
        let size = [m.logical_width as i32, m.logical_height as i32];
        let radius =
            if self.options.linux_csd && !self.options.decorations && !m.maximized && !m.fullscreen
            {
                self.options.corner_radius
            } else {
                0
            };
        let surface = self.surface.role.wl_surface();
        let interactive = self.options.input_mode != plico_renderer::WindowInputMode::Passthrough;
        if interactive && radius == 0 {
            // Restore the full input region when maximized or decorated.
            surface.set_input_region(None);
        }
        if self.blur.is_none() && (!interactive || radius == 0) {
            return;
        }
        let Ok(region) = sctk::compositor::Region::new(compositor) else {
            return;
        };
        plico_renderer::corner_shape::frame_region(size, 0, radius, |x, y, w, h| {
            region.add(x, y, w, h)
        });
        if interactive && radius > 0 {
            surface.set_input_region(Some(region.wl_region()));
        }
        let Some(blur) = &self.blur else { return };
        match blur {
            Blur::Kde(b) => {
                b.set_region(Some(region.wl_region()));
                b.commit();
            }
            Blur::Standard(b) => b.set_blur_region(Some(region.wl_region())),
        }
    }
}
