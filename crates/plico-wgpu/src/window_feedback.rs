//! Presentation timestamps for the exact surface commit, independently of
//! GPU completion. Winit owns socket reads. Never roundtrip on the UI thread.
use super::SurfaceHost;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    protocol::{
        wl_registry::{self, WlRegistry},
        wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::presentation_time::client::{
    wp_presentation::{self, WpPresentation},
    wp_presentation_feedback::{self, WpPresentationFeedback},
};

#[derive(Default)]
struct State {
    manager: Option<(u32, WpPresentation)>,
    monotonic: bool,
    last: Option<(Instant, Duration)>,
    pending: usize,
}

pub(super) struct Feedback {
    state: State,
    queue: EventQueue<State>,
    surface: WlSurface,
    _registry: WlRegistry,
    // Keep the foreign display and surface alive until our proxies are gone.
    _window: Arc<dyn SurfaceHost>,
}

impl Feedback {
    pub(super) fn new(window: Arc<dyn SurfaceHost>) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: both handles belong to the same window retained below.
        let (backend, id) = unsafe {
            (
                Backend::from_foreign_display(display.display.as_ptr().cast()),
                ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()).ok()?,
            )
        };
        let conn = Connection::from_backend(backend);
        let surface = WlSurface::from_id(&conn, id).ok()?;
        let queue = conn.new_event_queue();
        let registry = conn.display().get_registry(&queue.handle(), ());
        Some(Self {
            state: State::default(),
            queue,
            surface,
            _registry: registry,
            _window: window,
        })
    }

    pub(super) fn sample(&mut self) -> Option<(Instant, Duration)> {
        self.queue.dispatch_pending(&mut self.state).ok()?;
        self.state.last
    }

    pub(super) fn backlogged(&self) -> bool {
        self.state.pending >= super::flights::LIMIT
    }

    pub(super) fn request(&mut self, #[cfg(feature = "profiling")] probe: Tag) {
        #[cfg(not(feature = "profiling"))]
        let probe = ();
        self.sample();
        // Bound outstanding requests even if the compositor stops presenting.
        if !self.backlogged()
            && let Some((_, manager)) = &self.state.manager
        {
            manager.feedback(&self.surface, &self.queue.handle(), probe);
            self.state.pending += 1;
        }
    }
}

impl Drop for Feedback {
    fn drop(&mut self) {
        if let Some((_, manager)) = self.state.manager.take() {
            manager.destroy();
        }
    }
}

impl Dispatch<WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } if interface == WpPresentation::interface().name && state.manager.is_none() => {
                state.manager = Some((name, registry.bind(name, 1, q, ())));
            }
            wl_registry::Event::GlobalRemove { name }
                if state.manager.as_ref().is_some_and(|m| m.0 == name) =>
            {
                if let Some((_, manager)) = state.manager.take() {
                    manager.destroy();
                }
                state.last = None;
                state.monotonic = false;
            }
            _ => {}
        }
    }
}

impl Dispatch<WpPresentation, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpPresentation,
        event: wp_presentation::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_presentation::Event::ClockId { clk_id } = event {
            state.monotonic = clk_id == libc::CLOCK_MONOTONIC as u32;
        }
    }
}

#[cfg(feature = "profiling")]
type Tag = Option<crate::FrameProbe>;
#[cfg(not(feature = "profiling"))]
type Tag = ();

impl Dispatch<WpPresentationFeedback, Tag> for State {
    fn event(
        state: &mut Self,
        _: &WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        _probe: &Tag,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wp_presentation_feedback::Event;
        match event {
            Event::Presented {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
                refresh,
                ..
            } => {
                state.pending -= 1;
                state.last = None;
                if !state.monotonic || tv_nsec >= 1_000_000_000 {
                    return;
                }
                let sec = (u64::from(tv_sec_hi) << 32) | u64::from(tv_sec_lo);
                let stamp = Duration::new(sec, tv_nsec);
                #[cfg(feature = "profiling")]
                if let Some(probe) = _probe {
                    (probe.display)(probe.id, Some((stamp.as_nanos() as u64, refresh)));
                }
                let mut ts = libc::timespec {
                    tv_sec: 0,
                    tv_nsec: 0,
                };
                // SAFETY: ts is writable, and CLOCK_MONOTONIC has no epoch shared
                // with Instant by contract, so translate by the measured age.
                if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) } == 0 {
                    let now = Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32);
                    if let Some(age) = now.checked_sub(stamp)
                        && let Some(at) = Instant::now().checked_sub(age)
                    {
                        state.last = Some((at, Duration::from_nanos(refresh.into())));
                    }
                }
            }
            Event::Discarded => {
                state.pending -= 1;
                #[cfg(feature = "profiling")]
                if let Some(probe) = _probe {
                    (probe.display)(probe.id, None);
                }
            }
            _ => {}
        }
    }
}
