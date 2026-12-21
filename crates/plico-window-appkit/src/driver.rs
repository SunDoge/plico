use objc2::DefinedClass;
mod application;
mod drag;
mod input;
mod window;

use objc2::{
    MainThreadMarker,
    rc::{Retained, autoreleasepool},
};
use objc2_app_kit::*;
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSSize};
use plico_renderer::{
    FrameSource, TextContext, UiEvent, WakeCallback, WindowCommand, WindowMetrics, WindowOptions,
};
use plico_window::{Driver, Host, Key, Present, WindowEvents, WindowFrame, WindowMode};
use plico_window::{FrameDemand, FrameGate};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use snafu::{OptionExt, ResultExt, Whatever};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use window::Window;

/// Process-wide AppKit event pump. Keep it on the main thread. Native callbacks
/// write to per-view inboxes so they never reenter a borrowed host.
pub struct AppKitLoop {
    app: Retained<NSApplication>,
    delegate: Option<Retained<application::Application>>,
    windows: HashMap<Key, Window>,
    wake: WakeCallback,
    mtm: MainThreadMarker,
}

/// Run one native window on the calling thread. Handles window commands.
/// Use AppKitLoop directly for multi-window or custom effect handling.
pub fn run_source(source: impl FrameSource, options: WindowOptions) -> Result<(), Whatever> {
    plico_window::run_single(AppKitLoop::connect()?, source, options, "AppKit")
}

impl AppKitLoop {
    /// Drain native events for a window managed without a renderer. A close
    /// request returns None. Use this instead of Driver::tick, never both.
    pub fn poll_window(
        &mut self,
        key: Key,
        ime: Option<plico_renderer::ImeState>,
    ) -> Option<(WindowMetrics, WindowEvents)> {
        use objc2::DefinedClass;
        let window = self.windows.get_mut(&key)?;
        autoreleasepool(|_| {
            if window.view().ivars().close.replace(false) {
                return None;
            }
            // Event-only hosts have no initial GPU presentation.
            if !window.native.isVisible() && !window.native.isMiniaturized() {
                window.show();
            }
            window.view().sync_ime(ime);
            window.collect();
            Some((window.metrics(key), std::mem::take(&mut window.events)))
        })
    }

    /// Own the AppKit pump on the process main thread, never alongside Winit.
    pub fn connect() -> Result<Self, Whatever> {
        let mtm = MainThreadMarker::new().whatever_context("AppKit requires the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

        let pending = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(move || {
            if pending.swap(true, Ordering::AcqRel) {
                return;
            }
            let flag = pending.clone();
            // A main queue block alone does not make nextEvent return.
            dispatch2::DispatchQueue::main().exec_async(move || {
                flag.store(false, Ordering::Release);
                let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
                if let Some(event) =
                    NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
                        NSEventType::ApplicationDefined,
                        NSPoint::default(),
                        NSEventModifierFlags::empty(),
                        0., 0, None, 0, 0, 0,
                    )
                {
                    app.postEvent_atStart(&event, false);
                }
            });
        });
        let delegate = application::Application::install(&app, mtm, wake.clone());
        app.finishLaunching();
        Ok(Self {
            app,
            delegate,
            windows: HashMap::new(),
            wake,
            mtm,
        })
    }
}

impl Driver for AppKitLoop {
    fn application_events(&mut self) -> Vec<UiEvent> {
        self.delegate.as_ref().map_or_else(Vec::new, |d| d.drain())
    }
    fn frame(&self, key: Key) -> Option<&plico_window::WindowFrame> {
        Some(&self.windows.get(&key)?.frame)
    }
    fn wake(&self) -> WakeCallback {
        self.wake.clone()
    }
    fn open(&mut self, key: Key, options: WindowOptions) -> Result<(), Whatever> {
        if self.windows.contains_key(&key) {
            snafu::whatever!("Duplicate AppKit window key");
        }
        self.windows
            .insert(key, Window::open(self.mtm, options, &self.wake));
        Ok(())
    }
    fn open_modal(
        &mut self,
        key: Key,
        owner: Key,
        mut options: WindowOptions,
    ) -> Result<(), Whatever> {
        let parent = self
            .windows
            .get(&owner)
            .whatever_context("Missing sheet owner")?
            .native
            .clone();
        options.fullscreen = false;
        options.maximized = false;
        self.open(key, options)?;
        parent.beginSheet_completionHandler(&self.windows[&key].native, None);
        Ok(())
    }
    fn popup(
        &mut self,
        key: Key,
        owner: Key,
        mut options: WindowOptions,
        anchor: [i32; 2],
        rtl: bool,
    ) -> Result<Option<u32>, Whatever> {
        let parent = self
            .windows
            .get(&owner)
            .whatever_context("Missing popup owner")?;
        let mut at = parent
            .view()
            .convertPoint_toView(NSPoint::new(anchor[0] as f64, anchor[1] as f64), None);
        at = parent.native.convertPointToScreen(at);
        if rtl {
            at.x -= options.initial_inner_size.0 as f64;
        }
        let parent = parent.native.clone();
        options.decorations = false;
        options.titlebar_overlay = false;
        options.activate_on_show = false;
        self.open(key, options)?;
        let child = &self.windows[&key].native;
        child.setFrameTopLeftPoint(at);
        // SAFETY: child is a newly created window, distinct from its parent.
        unsafe {
            parent.addChildWindow_ordered(child, NSWindowOrderingMode::Above);
        }
        Ok(None)
    }
    fn remove(&mut self, key: Key) -> WindowEvents {
        let Some(mut w) = self.windows.remove(&key) else {
            return WindowEvents::default();
        };
        w.collect();
        std::mem::take(&mut w.events)
    }
    fn dispatch(&mut self, timeout: Option<Duration>) -> Result<(), Whatever> {
        let quit = pump(&self.app, timeout)?;
        self.check_displays();
        if quit {
            self.quit();
        }
        Ok(())
    }
    fn dispatch_with_hosts(
        &mut self,
        timeout: Option<Duration>,
        hosts: &mut dyn plico_window::nested::Hosts,
    ) -> Result<(), Whatever> {
        let handle = self.app.clone();
        let quit = plico_window::nested::pump(self, hosts, || pump(&handle, timeout))?;
        self.check_displays();
        if quit {
            self.quit();
        }
        Ok(())
    }
    fn request_redraw(&mut self, key: Key) {
        if let Some(w) = self.windows.get_mut(&key) {
            w.dirty = true;
        }
    }
    fn command(&mut self, key: Key, cmd: WindowCommand) {
        if let Some(w) = self.windows.get_mut(&key) {
            w.command(cmd)
        }
    }
    fn timeout(&self, key: Key, source: &dyn FrameSource) -> Option<Duration> {
        let w = self.windows.get(&key)?;
        if w.pending() {
            return Some(Duration::ZERO);
        }
        let gate = if w.occluded() {
            FrameGate::Hidden
        } else if w.clock.is_some() {
            FrameGate::AwaitDisplay
        } else {
            FrameGate::Open
        };
        w.frame.timeout(FrameDemand::new(source, w.dirty, gate))
    }
    fn tick(&mut self, key: Key, host: &mut dyn Host) -> Result<bool, Whatever> {
        let Some(w) = self.windows.get_mut(&key) else {
            return Ok(false);
        };
        autoreleasepool(|_| w.tick(key, host, &self.wake))
    }
    fn surface_parent(&self, key: Key) -> Option<Arc<dyn plico_wgpu::SurfaceHost>> {
        Some(self.windows.get(&key)?.surface.clone())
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
    fn keyboard_focused(&self, key: Key, _: Option<u32>) -> bool {
        self.windows
            .get(&key)
            .is_some_and(|w| w.native.isKeyWindow())
    }
    fn resize(&mut self, key: Key, width: u32, height: u32) -> bool {
        let Some(w) = self.windows.get_mut(&key) else {
            return false;
        };
        if width == 0 || height == 0 {
            return false;
        }
        w.native
            .setContentSize(NSSize::new(width.into(), height.into()));
        w.dirty = true;
        true
    }
    fn window_mode(&self, key: Key) -> Option<WindowMode> {
        let w = self.windows.get(&key)?;
        Some(WindowMode {
            maximized: w.maximized(),
            fullscreen: w.fullscreen(),
        })
    }
    fn position(&mut self, key: Key, at: [i32; 2]) -> bool {
        let Some(w) = self.windows.get(&key) else {
            return false;
        };
        w.position(at);
        true
    }
    fn capture(&mut self, key: Key) -> Result<([u32; 2], Vec<u8>), String> {
        let w = self.windows.get_mut(&key).ok_or("Unknown AppKit window")?;
        w.frame.capture(w.previous.ok_or("No AppKit frame")?)
    }
    fn events(&mut self, key: Key) -> Option<&mut WindowEvents> {
        let w = self.windows.get_mut(&key)?;
        w.collect();
        Some(&mut w.events)
    }
    fn supports_transparency(&self, key: Key) -> bool {
        self.windows.get(&key).is_some_and(|w| {
            w.options.background.requires_alpha() || w.frame.supports_transparency()
        })
    }
    fn place_top_right(&mut self, key: Key, margin: u32) -> bool {
        let Some(w) = self.windows.get(&key) else {
            return false;
        };
        let Some(screen) = w.native.screen() else {
            return false;
        };
        let frame = screen.visibleFrame();
        w.native.setFrameTopLeftPoint(NSPoint::new(
            frame.origin.x + frame.size.width - w.native.frame().size.width - margin as f64,
            frame.origin.y + frame.size.height - margin as f64,
        ));
        true
    }
    fn monitor_size(&self, key: Key) -> Option<[u32; 2]> {
        let size = self.windows.get(&key)?.native.screen()?.frame().size;
        Some([size.width as u32, size.height as u32])
    }
    fn monitor_refresh_millihertz(&self, key: Key) -> Option<u32> {
        self.windows.get(&key)?.refresh().map(|fps| fps * 1000)
    }
    fn text(&mut self, key: Key) -> Option<&mut TextContext> {
        Some(&mut self.windows.get_mut(&key)?.frame.text)
    }
}

fn pump(app: &NSApplication, timeout: Option<Duration>) -> Result<bool, Whatever> {
    let mut quit = false;
    autoreleasepool(|_| {
        let until = timeout.map_or_else(NSDate::distantFuture, |d| {
            NSDate::dateWithTimeIntervalSinceNow(d.as_secs_f64())
        });
        // SAFETY: Foundation's default mode is a process-lifetime constant.
        let mode = unsafe { NSDefaultRunLoopMode };
        if let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&until),
            mode,
            true,
        ) {
            if event.r#type() == NSEventType::KeyDown
                && event.keyCode() == 12
                && event
                    .modifierFlags()
                    .contains(NSEventModifierFlags::Command)
            {
                // Cmd-Q requests closure of every window. The host can veto
                // each request. Cmd-W stays local to the key window.
                quit = true;
            } else {
                app.sendEvent(&event);
            }
        }
        app.updateWindows();
    });
    Ok(quit)
}

impl AppKitLoop {
    fn check_displays(&mut self) {
        if self.delegate.as_ref().is_some_and(|d| d.changed()) {
            crate::macos_frame_clock::legacy::reset();
            for w in self.windows.values_mut() {
                w.view().ivars().rebind.set(true);
                w.view().ivars().changed.set(true);
                w.dirty = true;
            }
        }
    }
    fn quit(&self) {
        for w in self.windows.values() {
            w.view().ivars().close.set(true);
        }
    }
}

impl plico_window::nested::Tracking for AppKitLoop {
    fn tracking_key(&self, id: usize) -> Option<Key> {
        self.windows.iter().find_map(|(&key, w)| {
            (std::ptr::from_ref(w.view()) as usize == id && !w.view().ivars().close.get())
                .then_some(key)
        })
    }
    fn defer_close(&self, key: Key) {
        if let Some(w) = self.windows.get(&key) {
            w.view().ivars().close.set(true);
        }
    }
}
