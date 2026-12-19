use super::input::View;
use super::*;
use dispatch2::MainThreadBound;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, runtime::ProtocolObject};
use objc2_foundation::{NSRect, NSString};
use plico_renderer::{KeyPhase, WindowInputMode, WindowLevel};
use plico_wgpu::SurfaceHost;
use plico_window::InputStamp;
use raw_window_handle::*;

define_class!(
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "PlicoAppKitWindow"]
    pub(super) struct NativeWindow;

    impl NativeWindow {
        // AppKit otherwise excludes borderless windows from keyboard input.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool { true }
    }
);

pub(super) struct Surface(MainThreadBound<Retained<View>>);
impl Surface {
    fn view(&self) -> &View {
        self.0
            .get(MainThreadMarker::new().expect("AppKit main thread"))
    }
}
impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::appkit())
    }
}
impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let mtm = MainThreadMarker::new().ok_or(HandleError::Unavailable)?;
        let ptr = std::ptr::NonNull::from(&**self.0.get(mtm)).cast();
        // SAFETY: the view is retained by the surface and only exposed on the main thread.
        unsafe {
            Ok(WindowHandle::borrow_raw(
                AppKitWindowHandle::new(ptr).into(),
            ))
        }
    }
}
impl SurfaceHost for Surface {
    fn surface_size(&self) -> dpi::PhysicalSize<u32> {
        let v = self.view();
        let size = v.convertRectToBacking(v.bounds()).size;
        dpi::PhysicalSize::new(size.width.round() as u32, size.height.round() as u32)
    }
    fn scale_factor(&self) -> f64 {
        self.view().window().map_or(1., |w| w.backingScaleFactor())
    }
    fn show(&self) {}
    fn pre_present_notify(&self) {}
}

pub(super) struct Window {
    pub frame: WindowFrame,
    pub surface: Arc<Surface>,
    pub native: Retained<NativeWindow>,
    options: WindowOptions,
    pub dirty: bool,
    pub events: WindowEvents,
    pub previous: Option<WindowMetrics>,
    pub next: Option<Instant>,
}

fn mask(o: &WindowOptions) -> NSWindowStyleMask {
    let mut style = NSWindowStyleMask::empty();
    if o.decorations {
        style |= NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable;
        if o.titlebar_overlay {
            style |= NSWindowStyleMask::FullSizeContentView;
        }
    }
    if o.resizable {
        style |= NSWindowStyleMask::Resizable;
    }
    style
}

fn size((x, y): (u32, u32)) -> NSSize {
    NSSize::new(x.max(1) as f64, y.max(1) as f64)
}
fn level(level: WindowLevel) -> isize {
    match level {
        WindowLevel::AlwaysOnTop => 3,
        WindowLevel::AlwaysOnBottom => -1,
        WindowLevel::Normal => 0,
    }
}
fn desktop_top(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .firstObject()
        .map_or(0., |s| s.frame().size.height)
}

impl Window {
    pub fn open(mtm: MainThreadMarker, options: WindowOptions) -> Self {
        let rect = NSRect::new(NSPoint::default(), size(options.initial_inner_size));
        // SAFETY: The NSWindow subclass inherits the designated initializer. Close
        // must not consume a reference owned by Rust.
        let native: Retained<NativeWindow> = unsafe {
            let w: Retained<NativeWindow> = msg_send![
                NativeWindow::alloc(mtm),
                initWithContentRect: rect,
                styleMask: mask(&options),
                backing: NSBackingStoreType::Buffered,
                defer: false
            ];
            w.setReleasedWhenClosed(false);
            w
        };
        native.setTitle(&NSString::from_str(&options.title));
        native.setLevel(level(options.window_level));
        native.setHasShadow(options.has_shadow);
        native.setIgnoresMouseEvents(options.input_mode == WindowInputMode::Passthrough);
        native.setTitlebarAppearsTransparent(options.titlebar_overlay);
        native.setAcceptsMouseMovedEvents(true);
        if let Some(min) = options.min_inner_size {
            native.setContentMinSize(size(min));
        }
        if let Some(max) = options.max_inner_size {
            native.setContentMaxSize(size(max));
        }
        if options.background.requires_alpha() {
            native.setOpaque(false);
            native.setBackgroundColor(Some(&NSColor::clearColor()));
        }
        let view = View::create(mtm, rect);
        native.setContentView(Some(&view));
        native.setDelegate(Some(ProtocolObject::from_ref(&*view)));
        native.makeFirstResponder(Some(&view));
        let window = Self {
            surface: Arc::new(Surface(MainThreadBound::new(view, mtm))),
            native,
            options,
            frame: WindowFrame::default(),
            dirty: true,
            events: WindowEvents::default(),
            previous: None,
            next: None,
        };
        if let Some((x, y)) = window.options.initial_position {
            window.position([x, y]);
        } else if window.options.centered {
            window.native.center();
        }
        window.show();
        if window.options.fullscreen {
            window.native.toggleFullScreen(None);
        } else if window.options.maximized && !window.native.isZoomed() {
            window.native.zoom(None);
        }
        window
    }
    fn show(&self) {
        if self.options.activate_on_show {
            self.native.makeKeyAndOrderFront(None);
            #[allow(deprecated)]
            NSApplication::sharedApplication(self.native.mtm()).activateIgnoringOtherApps(true);
        } else {
            self.native.orderFront(None);
        }
    }
    pub fn position(&self, [x, y]: [i32; 2]) {
        self.native.setFrameTopLeftPoint(NSPoint::new(
            x as f64,
            desktop_top(self.native.mtm()) - y as f64,
        ));
    }
    pub fn view(&self) -> &View {
        self.surface.view()
    }
    pub fn refresh(&self) -> Option<u32> {
        u32::try_from(self.native.screen()?.maximumFramesPerSecond())
            .ok()
            .filter(|n| *n > 0)
    }
    pub fn fullscreen(&self) -> bool {
        self.native
            .styleMask()
            .contains(NSWindowStyleMask::FullScreen)
    }
    pub fn pending(&self) -> bool {
        self.view().ivars().close.get()
            || !self.view().ivars().events.borrow().is_empty()
            || !self.events.is_empty()
    }
    pub fn collect(&mut self) {
        self.events
            .0
            .append(&mut self.surface.view().ivars().events.borrow_mut().0);
    }
    pub fn command(&mut self, cmd: WindowCommand) {
        use WindowCommand::*;
        let w = &self.native;
        let app = NSApplication::sharedApplication(w.mtm());
        match cmd {
            Close => self.view().ivars().close.set(true),
            Minimize => w.miniaturize(None),
            SetMaximized(value) if w.isZoomed() != value => w.zoom(None),
            ToggleMaximized => w.zoom(None),
            SetFullscreen(value) if value != self.fullscreen() => w.toggleFullScreen(None),
            ToggleFullscreen => w.toggleFullScreen(None),
            SetTitle(title) => w.setTitle(&NSString::from_str(&title)),
            RestoreTitle => w.setTitle(&NSString::from_str(&self.options.title)),
            RequestAttention => {
                app.requestUserAttention(NSRequestUserAttentionType::InformationalRequest);
            }
            SetDecorations(value) => {
                self.options.decorations = value;
                w.setStyleMask(mask(&self.options));
            }
            SetWindowLevel(value) => w.setLevel(level(value)),
            StartDragging => {
                if let Some(event) = app.currentEvent()
                    && event.r#type() == NSEventType::LeftMouseDown
                    && event.windowNumber() == w.windowNumber()
                {
                    w.performWindowDragWithEvent(&event);
                }
            }
            Show => self.show(),
            SetMaximized(_) | SetFullscreen(_) => {}
        }
        self.dirty = true;
    }
    pub fn tick(
        &mut self,
        key: Key,
        host: &mut dyn Host,
        wake: &WakeCallback,
    ) -> Result<bool, Whatever> {
        self.collect();
        if self.view().ivars().close.get() {
            return Ok(true);
        }
        self.dirty |= self.frame.maintain(host)?;
        let physical = self.surface.surface_size();
        let rect = self.native.frame();
        let size = self.view().bounds().size;
        let mut m = WindowMetrics {
            window_key: key,
            physical_width: physical.width,
            physical_height: physical.height,
            logical_width: size.width.round() as u32,
            logical_height: size.height.round() as u32,
            scale_factor: self.surface.scale_factor(),
            focused: self.native.isKeyWindow(),
            maximized: self.native.isZoomed(),
            fullscreen: self.fullscreen(),
            occluded: self.native.isMiniaturized(),
            outer_x: Some(rect.origin.x.round() as i32),
            outer_y: Some(
                (desktop_top(self.native.mtm()) - rect.origin.y - rect.size.height).round() as i32,
            ),
            ..Default::default()
        };
        host.update_metrics(&mut m);
        if self.previous != Some(m) {
            if self.previous.is_none_or(|p| p.occluded != m.occluded) {
                self.frame.set_occluded(m.occluded);
            }
            self.previous = Some(m);
            host.dispatch(UiEvent::WindowMetrics(m));
            self.dirty = true;
        }
        let mut consume = false;
        for e in self.events.0.drain(..) {
            if std::mem::take(&mut consume)
                && matches!(
                    e.event,
                    UiEvent::TextInput(_) | UiEvent::Ime(plico_renderer::ImeEvent::Commit(_))
                )
            {
                continue;
            }
            host.source()
                .prepare_for_input(&mut self.frame.text, &e.event)
                .whatever_context("Prepare AppKit input")?;
            let down = matches!(&e.event,UiEvent::Key(k) if k.phase==KeyPhase::Down);
            let r = match (e.stamp, e.event) {
                (InputStamp::ImeClient(id), UiEvent::Ime(edit)) => {
                    if host.native_ime_state().is_none_or(|s| s.client_id != id) {
                        continue;
                    }
                    host.dispatch_ime(edit, id)
                }
                (_, event) => host.dispatch(event),
            };
            consume = down && r.consume_key_text;
            if let Some(request) = r.clipboard {
                input::clipboard(host, request);
                self.dirty = true;
            }
            self.dirty |= r.request_redraw;
        }
        let mut commands = Vec::new();
        self.dirty |= host.poll(&mut commands);
        let now = Instant::now();
        let src = host.source();
        let animated = (src.has_anim() && self.next.is_none_or(|at| at <= now))
            || src.animation_deadline().is_some_and(|at| at <= now);
        if !m.occluded
            && (self.dirty || animated)
            && self.frame.redraw_delay(now) == Some(Duration::ZERO)
        {
            let result = self.frame.draw(
                host,
                self.surface.clone(),
                self.options.background.requires_alpha(),
                m,
                wake,
            )?;
            self.dirty = matches!(result, Present::Deferred);
            self.next = matches!(result, Present::Unchanged)
                .then(|| now + Duration::from_secs_f64(1. / self.refresh().unwrap_or(60) as f64));
            self.dirty |= host.poll(&mut commands);
        }
        self.view().sync(host);
        for command in commands {
            self.command(command);
        }
        Ok(self.view().ivars().close.get() || host.exiting())
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        self.native.setDelegate(None);
        if let Some(parent) = self.native.parentWindow() {
            parent.removeChildWindow(&self.native);
        }
        self.native.close();
    }
}
