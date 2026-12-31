//! A native driver consumes the recorded Scene without a CPU pixel round-trip.
#[cfg(not(target_os = "macos"))]
mod clipboard;
mod commands;
mod event;
mod input;

use crate::{
    abi::{Bytes, Handles, Size},
    error::{Result, argument, boundary, host},
    gpu::{self, Gpu},
};
use event::Event;
use input::Input;
use peniko::Color;
use plico::CursorStyle;
use plico_renderer::{
    EffectRequest, EventResponse, FrameSource, FrameSourceError, ImeState, Scene, TextContext,
    UiEvent, WakeCallback, WindowOptions,
    platform::{EffectQueue, WindowBackground},
};
use std::{
    cell::RefCell,
    ffi::c_void,
    rc::Rc,
    time::{Duration, Instant},
};

thread_local! {
    static INPUT: Handles<Input> = Handles::default();
}

#[repr(C)]
pub struct Frame {
    window: u64,
    gpu: u64,
    size: Size,
    scale: f32,
    seconds: f64,
}

type OnFrame = unsafe extern "C" fn(*mut c_void, *const Frame, *mut u32) -> i32;
type OnEvent = unsafe extern "C" fn(*mut c_void, *const Event) -> u32;

#[repr(C)]
pub struct Options {
    title: Bytes,
    app_id: Bytes,
    width: u32,
    height: u32,
    min_width: u32,
    min_height: u32,
    flags: u32,
    background: u32,
    on_frame: Option<OnFrame>,
    on_event: Option<OnEvent>,
    user: *mut c_void,
}

impl Options {
    unsafe fn native(&self) -> Result<WindowOptions> {
        if self.width == 0
            || self.height == 0
            || self.flags & !63 != 0
            || [self.width, self.height, self.min_width, self.min_height]
                .iter()
                .any(|&n| n > u16::MAX as u32)
        {
            return Err(argument("invalid initial window size or flags"));
        }
        let title = unsafe { self.title.utf8()? };
        let app = unsafe { self.app_id.utf8()? };
        if title.contains('\0') || app.contains('\0') {
            return Err(argument("embedded NUL in window title or application id"));
        }
        let mut options = WindowOptions::titled(title, self.width, self.height)
            .decorations(self.flags & 1 == 0)
            .resizable(self.flags & 2 == 0)
            .centered(self.flags & 4 != 0)
            .maximized(self.flags & 8 != 0)
            .fullscreen(self.flags & 16 != 0)
            .background(match self.background {
                0 => WindowBackground::Opaque,
                1 => WindowBackground::Transparent,
                2 => WindowBackground::Blurred,
                3 => WindowBackground::Mica,
                _ => return Err(argument("invalid background mode")),
            });
        if !app.is_empty() {
            options = options.app_id(app);
        }
        if self.min_width != 0 || self.min_height != 0 {
            options = options.min_inner_size(self.min_width, self.min_height);
        }
        Ok(options.normalized())
    }
}

struct Source {
    id: u64,
    gpu_id: u64,
    gpu: Rc<RefCell<Gpu>>,
    input: Rc<RefCell<Input>>,
    on_frame: OnFrame,
    on_event: Option<OnEvent>,
    user: *mut c_void,
    effects: EffectQueue,
    start: Instant,
    animate: bool,
    deadline: Option<Instant>,
    base: Color,
    direct: bool,
}

impl Drop for Source {
    fn drop(&mut self) {
        self.gpu.borrow_mut().detach();
    }
}

impl Source {
    fn dispatch(&mut self, event: &Event) -> u32 {
        let Some(callback) = self.on_event else {
            return 0;
        };
        // No Rust RefCell borrow or mailbox lock may span foreign code.
        unsafe { callback(self.user, event) }
    }
}

impl FrameSource for Source {
    fn set_gpu_context(&mut self, context: Option<plico_renderer::GpuContext>) {
        if self.direct {
            let gpu = context
                .as_ref()
                .and_then(|ctx| ctx.downcast_ref::<plico_wgpu::ExternalGpuContext>());
            self.gpu.borrow_mut().set_device(gpu.cloned());
        }
    }

    fn render_frame(
        &mut self,
        scene: &mut Scene,
        text: &mut TextContext,
        size: (u32, u32),
        scale: f64,
    ) -> std::result::Result<(usize, f64, f64), FrameSourceError> {
        self.render_logical_frame(scene, text, (size.0 as f32, size.1 as f32), scale)
    }

    fn render_logical_frame(
        &mut self,
        scene: &mut Scene,
        _text: &mut TextContext,
        (width, height): (f32, f32),
        scale: f64,
    ) -> std::result::Result<(usize, f64, f64), FrameSourceError> {
        let start = Instant::now();
        let frame = Frame {
            window: self.id,
            gpu: self.gpu_id,
            size: Size { width, height },
            scale: scale as f32,
            seconds: self.start.elapsed().as_secs_f64(),
        };
        let mut next_ms = u32::MAX;
        crate::error::frame_callback(|| unsafe {
            (self.on_frame)(self.user, &frame, &mut next_ms)
        })
        .map_err(FrameSourceError::new)?;
        self.animate = next_ms == 0;
        self.deadline = (next_ms != u32::MAX && !self.animate)
            .then(|| start + Duration::from_millis(next_ms.into()));
        let gpu = self.gpu.borrow();
        self.base = gpu.clear;
        scene.clone_from(&gpu.scene);
        Ok((
            scene.commands.len(),
            start.elapsed().as_secs_f64() * 1000.,
            0.,
        ))
    }

    fn handle_event(&mut self, native: UiEvent) -> EventResponse {
        #[cfg(not(target_os = "macos"))]
        if matches!(native, UiEvent::Focus(false)) {
            self.input.borrow_mut().clipboard.cancel_pastes();
        }
        let Some(event) = Event::from_native(self.id, &native) else {
            return EventResponse::default();
        };
        self.input.borrow_mut().in_event = true;
        let flags = self.dispatch(&event);
        let mut input = self.input.borrow_mut();
        input.in_event = false;
        EventResponse {
            handled: flags & 1 != 0,
            request_redraw: flags & 2 != 0,
            consume_key_text: flags & 4 != 0,
            #[cfg(target_os = "macos")]
            clipboard: input.clipboard.take(),
            ..EventResponse::default()
        }
    }

    fn pointer_cursor(&self) -> CursorStyle {
        self.input.borrow().cursor
    }
    fn ime_state(&self) -> Option<ImeState> {
        self.input.borrow().ime.clone()
    }
    fn close_requested(&mut self) -> bool {
        self.dispatch(&Event::close(self.id)) & 1 != 0
    }
    fn base_color(&self) -> Color {
        self.base
    }
    fn has_anim(&self) -> bool {
        self.animate
    }
    fn animation_deadline(&self) -> Option<Instant> {
        self.deadline
    }
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        commands::install(wake);
    }
    fn poll_async(&mut self) -> bool {
        let mut redraw = false;
        #[cfg(not(target_os = "macos"))]
        {
            let pending = self.input.borrow().clipboard.pending();
            for _ in 0..pending {
                let Some(text) = self.input.borrow_mut().clipboard.take_paste() else {
                    break;
                };
                redraw |= self.handle_event(UiEvent::Paste(text)).request_redraw;
            }
        }
        redraw |= commands::poll(&mut self.effects);
        redraw
    }
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effects.pop()
    }
}

#[cfg(target_os = "linux")]
fn run(source: Source, options: WindowOptions) -> std::result::Result<(), snafu::Whatever> {
    let set = |key: &str| std::env::var_os(key).is_some_and(|v| !v.is_empty());
    if set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET") {
        let driver = plico_window_wayland::WaylandLoop::connect()?;
        plico_window::run_single_with(
            driver,
            |driver, key| {
                source
                    .input
                    .borrow_mut()
                    .clipboard
                    .bind(driver.clipboard(key), driver.wake());
                source
            },
            options,
            "Wayland",
        )
    } else {
        let driver = plico_window_x11::X11Loop::connect()?;
        plico_window::run_single(driver, source, options, "X11")
    }
}

#[cfg(target_os = "macos")]
use plico_window_appkit::run_source as run;
#[cfg(target_os = "windows")]
use plico_window_win32::run_source as run;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_window_run_v1(gpu_id: u64, options: *const Options) -> i32 {
    boundary(|| {
        let options = &unsafe { crate::abi::input(options, 1)? }[0];
        let on_frame = options
            .on_frame
            .ok_or_else(|| argument("missing frame callback"))?;
        let native = unsafe { options.native()? };
        let gpu = gpu::context(gpu_id)?;
        let session = commands::Session::begin()?;
        let direct = options.flags & 32 != 0;
        gpu.borrow_mut().attach()?;
        let source = Source {
            id: session.0,
            gpu_id,
            gpu,
            input: INPUT.with(|handles| handles.get(session.0))?,
            on_frame,
            on_event: options.on_event,
            user: options.user,
            effects: EffectQueue::default(),
            start: Instant::now(),
            animate: false,
            direct,
            deadline: None,
            base: if options.background == 0 {
                Color::BLACK
            } else {
                Color::TRANSPARENT
            },
        };
        let launch = || run(source, native).map_err(|error| host(snafu::Report::from_error(error)));
        if direct {
            plico_wgpu::with_external_gpu_queue(launch)
        } else {
            launch()
        }
    })
}
