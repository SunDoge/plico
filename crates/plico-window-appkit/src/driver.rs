mod input;
mod run;
mod window;
pub use run::run_source;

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
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use snafu::{OptionExt, ResultExt, Whatever};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use window::Window;

/// Process-wide AppKit event pump. Keep it on the main thread. Native callbacks
/// write to per-view inboxes so they never reenter a borrowed host.
pub struct AppKitLoop {
    app: Retained<NSApplication>,
    windows: HashMap<Key, Window>,
    wake: WakeCallback,
    mtm: MainThreadMarker,
}

impl AppKitLoop {
    /// Own the AppKit pump on the process main thread, never alongside Winit.
    pub fn connect() -> Result<Self, Whatever> {
        let mtm = MainThreadMarker::new().whatever_context("AppKit requires the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.finishLaunching();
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
        Ok(Self {
            app,
            windows: HashMap::new(),
            wake,
            mtm,
        })
    }
}

impl Driver for AppKitLoop {
    fn wake(&self) -> WakeCallback {
        self.wake.clone()
    }
    fn open(&mut self, key: Key, options: WindowOptions) -> Result<(), Whatever> {
        if self.windows.contains_key(&key) {
            snafu::whatever!("Duplicate AppKit window key");
        }
        self.windows.insert(key, Window::open(self.mtm, options));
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
        autoreleasepool(|_| {
            let until = timeout.map_or_else(NSDate::distantFuture, |d| {
                NSDate::dateWithTimeIntervalSinceNow(d.as_secs_f64())
            });
            // SAFETY: Foundation's default mode is a process-lifetime constant.
            let mode = unsafe { NSDefaultRunLoopMode };
            if let Some(event) = self.app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                Some(&until),
                mode,
                true,
            ) {
                self.app.sendEvent(&event);
            }
            self.app.updateWindows();
        });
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
        let now = Instant::now();
        let delay = if w.native.isMiniaturized() {
            None
        } else if w.dirty {
            w.frame.redraw_delay(now)
        } else if source.has_anim() {
            Some(w.next.unwrap_or(now).saturating_duration_since(now))
        } else {
            source
                .animation_deadline()
                .map(|d| d.saturating_duration_since(now))
        };
        delay.into_iter().chain(w.frame.maintenance()).min()
    }
    fn tick(&mut self, key: Key, host: &mut dyn Host) -> Result<bool, Whatever> {
        let Some(w) = self.windows.get_mut(&key) else {
            return Ok(false);
        };
        autoreleasepool(|_| w.tick(key, host, &self.wake))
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
            maximized: w.native.isZoomed(),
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
        self.windows
            .get(&key)
            .is_some_and(|w| w.frame.supports_transparency())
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
