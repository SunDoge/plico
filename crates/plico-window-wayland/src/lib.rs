//! Multi-window Wayland host. No Winit event loop is required.
#![cfg(target_os = "linux")]

// Bind the proxy's event type and the user data supplied at object creation.
// Connection-independent handlers only need the queue for creating children.
macro_rules! wayland_event {
    ($proxy:ty, $data:ty, |$state:pat_param, $object:pat_param, $event:pat_param, $user:pat_param, $queue:pat_param| $body:block $(,)?) => {
        impl wayland_client::Dispatch<$proxy, $data> for crate::State {
            fn event(
                $state: &mut Self,
                $object: &$proxy,
                $event: <$proxy as wayland_client::Proxy>::Event,
                $user: &$data,
                _: &wayland_client::Connection,
                $queue: &wayland_client::QueueHandle<Self>,
            ) $body
        }
    };
}

mod activation;
mod blur;
mod clipboard;
mod dialog_parent;
mod drag;
mod driver;
mod gesture;
mod modal;
mod tablet;
mod touch;
pub use driver::WaylandLoop;
use plico_renderer::platform::WindowResourceKey as Key;
use std::collections::HashMap;
use wayland_client::protocol::wl_surface::WlSurface;
mod commands;
mod cursor;
mod decor;
mod icon;
mod idle;
mod ime;
mod input;
mod layer;
mod output;
pub use plico_window::{Driver, Host};
use plico_window::{InputStamp, Present, WindowFrame};
mod constraint;
mod data_device;
mod pipe;
mod popup;
mod primary;
mod resize;
mod surface;

use plico_renderer::{WakeCallback, WindowCommand};
use wayland_protocols_plasma::blur::client::{
    org_kde_kwin_blur::OrgKdeKwinBlur, org_kde_kwin_blur_manager::OrgKdeKwinBlurManager,
};
wayland_client::delegate_noop!(State: OrgKdeKwinBlurManager);
wayland_client::delegate_noop!(State: OrgKdeKwinBlur);

use plico_renderer::{FrameSource, TextContext, UiEvent, WindowMetrics, WindowOptions};
#[cfg(feature = "tree")]
use plico_tree::{TreeSource, TreeView};

use sctk::{
    compositor::CompositorState,
    output::OutputState,
    reexports::{
        calloop::{EventLoop, LoopHandle, ping},
        calloop_wayland_source::WaylandSource,
    },
    registry::RegistryState,
    seat::pointer::cursor_shape::CursorShapeManager,
    shell::{
        WaylandSurface,
        wlr_layer::LayerShell,
        xdg::{XdgShell, window::WindowDecorations},
    },
};
use smithay_client_toolkit as sctk;
use snafu::{ResultExt, Whatever};
use std::sync::Arc;
use std::time::{Duration, Instant};
use surface::Surface;
use wayland_client::{Connection, globals::registry_queue_init};

struct State {
    registry: RegistryState,
    output: OutputState,
    compositor: Arc<CompositorState>,
    sub: Option<Arc<sctk::subcompositor::SubcompositorState>>,
    shm: sctk::shm::Shm,
    cursor_shapes: Option<CursorShapeManager>,
    devices: Vec<Devices>,
    next_seat: u32,
    globals: Arc<wayland_client::globals::GlobalList>,
    handle: LoopHandle<'static, Self>,
    windows: HashMap<Key, Toplevel>,
    blur: Option<blur::BlurManager>,
    exporter: Option<dialog_parent::Exporter>,
    activation: Option<activation::Manager>,
    idle: Option<idle::Manager>,
}

type Windows = HashMap<Key, Toplevel>;

struct Devices {
    id: u32,
    seat: wayland_client::protocol::wl_seat::WlSeat,
    keyboard_target: Option<Key>,
    pointer_target: Option<Key>,
    ime_target: Option<Key>,
    input: input::Input,
    constraint: constraint::Constraints,
    drag: drag::Transfer,
    primary: primary::Primary,
    clipboard: std::rc::Rc<clipboard::Selection>,
    tablet: tablet::Tablet,
    touch: touch::Touch,
    gestures: gesture::Gestures,
    ime: ime::Ime,
}
impl State {
    fn owner(&self, s: &WlSurface) -> Option<Key> {
        self.windows
            .iter()
            .find_map(|(key, w)| (w.surface.role.wl_surface() == s).then_some(*key))
    }
    fn window(&mut self, s: &WlSurface) -> Option<&mut Toplevel> {
        self.windows.get_mut(&self.owner(s)?)
    }
}
struct Toplevel {
    idle_inhibitor: Option<idle::Inhibitor>,
    _modal_hint: Option<modal::Hint>,
    monitor: Option<output::MonitorMode>,
    title: Option<String>,
    dialog_parent: Option<dialog_parent::Export>,
    render: WindowFrame,
    blur: Option<blur::Blur>,
    previous: Option<WindowMetrics>,
    surface: Arc<Surface>,
    configure: Option<sctk::shell::xdg::window::WindowConfigure>,
    floating_size: (u32, u32),
    size_hints: decor::SizeHints,
    grips: Vec<resize::Grip>,
    frame_scale: f64,
    fractional_preferred: bool,
    frame: Option<sctk_adwaita::AdwaitaFrame<State>>,
    options: WindowOptions,
    events: plico_window::WindowEvents,
    last_seat: Option<u32>,
    // Most recent modifier publisher last. Key events still carry seat-local state.
    focused_seats: Vec<(u32, plico::Modifiers)>,
    selection: std::rc::Rc<clipboard::Router>,
    configured: bool,
    mapped: bool,
    activation: activation::Pending,
    mode_requests: commands::ModeRequests,
    close: bool,
    dirty: bool,
    metrics: WindowMetrics,
}

/// Run a Tree view on the calling thread until the compositor requests close.
#[cfg(feature = "tree")]
pub fn run(options: WindowOptions, view: impl TreeView) -> Result<(), Whatever> {
    let mut source = TreeSource::for_window(view, &options);
    run_source(options, &mut source)
}

/// Drive an existing frame source with compositor callbacks and asynchronous wakes.
pub fn run_source(
    options: WindowOptions,
    mut source: &mut dyn FrameSource,
) -> Result<(), Whatever> {
    run_host(options, &mut source)
}

/// Run one toplevel without constructing a Winit event loop.
pub fn run_host(options: WindowOptions, host: &mut dyn Host) -> Result<(), Whatever> {
    let mut driver = WaylandLoop::connect()?;
    let key = plico_renderer::platform::initial_window_resource_key(0);
    driver.open(key, options)?;
    host.set_wake(driver.wake());
    host.dispatch(UiEvent::AppLifecycle(
        plico_renderer::AppLifecycleEvent::Resumed,
    ));
    let result = (|| {
        while !host.exiting() {
            driver.dispatch(driver.timeout(key, host.source()))?;
            if driver.tick(key, host)? && !host.source().close_requested() {
                break;
            }
        }
        Ok(())
    })();
    host.source().set_gpu_context(None);
    host.set_wake(Arc::new(|| {}));
    result
}

#[cfg(test)]
mod test_seat;
#[cfg(test)]
mod test_weston;

/// Tag events at their origin, before the shell can reorder or filter them.
struct Writer<'a> {
    seat: u32,
    events: &'a mut plico_window::WindowEvents,
    stamp: InputStamp,
}
impl Writer<'_> {
    fn with_press_serial(mut self, press_serial: Option<u32>) -> Self {
        self.stamp = press_serial.map_or(InputStamp::None, InputStamp::PointerPress);
        self
    }
    fn with_ime_session(mut self, session: u32) -> Self {
        self.stamp = InputStamp::Ime(session);
        self
    }
}
trait Sink {
    fn push(&mut self, event: UiEvent);
    fn disable_ime(&mut self, client: u64);
}
impl Sink for Writer<'_> {
    fn push(&mut self, event: UiEvent) {
        self.events.0.push(plico_window::WindowEvent {
            seat: self.seat,
            event,
            stamp: self.stamp,
        });
    }

    fn disable_ime(&mut self, client: u64) {
        self.events.0.push(plico_window::WindowEvent {
            seat: self.seat,
            event: UiEvent::Ime(plico_renderer::ImeEvent::Disabled),
            stamp: InputStamp::ImeDisabled(client),
        });
    }
}
impl Sink for Vec<UiEvent> {
    fn push(&mut self, event: UiEvent) {
        Vec::push(self, event);
    }

    fn disable_ime(&mut self, _: u64) {
        self.push(UiEvent::Ime(plico_renderer::ImeEvent::Disabled));
    }
}
impl Toplevel {
    fn input_from(&mut self, id: u32) -> Writer<'_> {
        Writer {
            seat: id,
            events: &mut self.events,
            stamp: InputStamp::None,
        }
    }
}
