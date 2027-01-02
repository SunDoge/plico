mod titlebar;
use super::input::View;
use super::*;
use dispatch2::MainThreadBound;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, runtime::ProtocolObject};
use objc2_foundation::{NSRect, NSString};
use plico_renderer::{KeyPhase, WindowInputMode, WindowLevel};
use plico_wgpu::SurfaceHost;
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

        // Like MyGO internal/darwin/window.go, allow a borderless document
        // window to own the active shadow. A popup may take keyboard focus
        // without taking main-window status away from its owner.
        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            !self.isSheet() && self.parentWindow().is_none() && !self.ignoresMouseEvents()
        }
    }
);

pub(super) struct Surface {
    view: MainThreadBound<Retained<View>>,
    activate: bool,
    shown: AtomicBool,
}
impl Surface {
    fn view(&self) -> &View {
        self.view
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
        let ptr = std::ptr::NonNull::from(&**self.view.get(mtm)).cast();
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
    fn show(&self) {
        let Some(window) = self.view().window() else {
            return;
        };
        self.shown.store(true, Ordering::Relaxed);
        if window.isSheet() {
            return;
        }
        if self.activate {
            window.makeKeyAndOrderFront(None);
            #[allow(deprecated)]
            NSApplication::sharedApplication(window.mtm()).activateIgnoringOtherApps(true);
        } else {
            window.orderFront(None);
        }
    }
    fn pre_present_notify(&self) {}
}

pub(super) struct Window {
    pub frame: WindowFrame,
    pub surface: Arc<Surface>,
    pub native: Retained<NativeWindow>,
    pub options: WindowOptions,
    pub clock: Option<crate::macos_frame_clock::NativeFrameClock>,
    pub dirty: bool,
    pub events: WindowEvents,
    pub previous: Option<WindowMetrics>,
}

fn mask(o: &WindowOptions) -> NSWindowStyleMask {
    let mut style = NSWindowStyleMask::empty();
    if o.decorations || o.titlebar_overlay {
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

// AppKit gives plain borderless windows a small, inactive-looking shadow.
// Full-size content keeps the system window frame even for custom controls.
fn configure_titlebar(window: &NSWindow, options: &WindowOptions) {
    window.setTitlebarAppearsTransparent(options.titlebar_overlay);
    window.setTitleVisibility(if options.titlebar_overlay {
        NSWindowTitleVisibility::Hidden
    } else {
        NSWindowTitleVisibility::Visible
    });
    for kind in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = window.standardWindowButton(kind) {
            button.setHidden(!options.decorations);
        }
    }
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
    pub fn open(mtm: MainThreadMarker, options: WindowOptions, wake: &WakeCallback) -> Self {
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
        configure_titlebar(&native, &options);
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
        // WebKit and vibrancy need siblings beneath the Metal surface.
        let content = NSView::initWithFrame(NSView::alloc(mtm), rect);
        content.setWantsLayer(true);
        native.setContentView(Some(&content));
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content.addSubview(&view);
        view.ivars().notify.replace(Some(wake.clone()));
        native.setDelegate(Some(ProtocolObject::from_ref(&*view)));
        native.makeFirstResponder(Some(&view));
        let surface = Arc::new(Surface {
            view: MainThreadBound::new(view, mtm),
            activate: options.activate_on_show,
            shown: AtomicBool::new(false),
        });
        let frame = WindowFrame::default();
        let window = Self {
            clock: crate::macos_frame_clock::NativeFrameClock::new(
                surface.as_ref(),
                frame.signal(wake.clone()),
            ),
            surface,
            native,
            options,
            frame,
            dirty: true,
            events: WindowEvents::default(),
            previous: None,
        };
        if let Some((x, y)) = window.options.initial_position {
            window.position([x, y]);
        } else if window.options.centered {
            window.native.center();
        }
        window.sync_titlebar();
        if window.options.fullscreen {
            window.native.toggleFullScreen(None);
        } else if window.options.maximized && !window.maximized() {
            window.native.zoom(None);
        }
        window
    }
    pub fn show(&self) {
        self.surface.show();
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
    pub fn maximized(&self) -> bool {
        let window = &self.native;
        let required = NSWindowStyleMask::Titled | NSWindowStyleMask::Resizable;
        if window.styleMask().contains(required) {
            return window.isZoomed();
        }
        // AppKit's isZoomed is unreliable for borderless windows. Compare
        // their frame with the screen's work area, in logical coordinates.
        let Some(screen) = window.screen() else {
            return false;
        };
        let frame = window.frame();
        let work = screen.visibleFrame();
        (frame.origin.x - work.origin.x).abs() <= 1.0
            && (frame.origin.y - work.origin.y).abs() <= 1.0
            && (frame.size.width - work.size.width).abs() <= 1.0
            && (frame.size.height - work.size.height).abs() <= 1.0
    }
    pub fn fullscreen(&self) -> bool {
        self.native
            .styleMask()
            .contains(NSWindowStyleMask::FullScreen)
    }
    pub fn occluded(&self) -> bool {
        // Never park a hidden window waiting for its first presentation.
        self.native.isMiniaturized()
            || (self.surface.shown.load(Ordering::Relaxed)
                && !self
                    .native
                    .occlusionState()
                    .contains(NSWindowOcclusionState::Visible))
    }
    pub fn pending(&self) -> bool {
        self.view().ivars().changed.get()
            || self.view().ivars().close.get()
            || !self.view().ivars().events.borrow().is_empty()
            || !self.events.is_empty()
    }
    fn sync_titlebar(&self) {
        if self.options.titlebar_overlay
            && self.options.decorations
            && self.options.titlebar_height > 0
        {
            titlebar::align(&self.native, self.options.titlebar_height);
        }
    }
    pub fn collect(&mut self) {
        // AppKit can restore the original frames on resize, screen changes
        // and fullscreen transitions. Avoid touching views on animation ticks.
        if self.view().ivars().changed.replace(false) {
            self.sync_titlebar();
        }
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
            SetMaximized(value) if self.maximized() != value => w.zoom(None),
            ToggleMaximized => w.zoom(None),
            SetFullscreen(value) if value != self.fullscreen() => w.toggleFullScreen(None),
            ToggleFullscreen => w.toggleFullScreen(None),
            SetTitle(title) => w.setTitle(&NSString::from_str(&title)),
            RestoreTitle => w.setTitle(&NSString::from_str(&self.options.title)),
            RequestAttention => {
                app.requestUserAttention(NSRequestUserAttentionType::InformationalRequest);
            }
            SetTitlebarHeight(points) => {
                self.options.titlebar_height = points;
                self.sync_titlebar();
                return;
            }
            SetTitlebarOverlay(enabled) => {
                self.options.titlebar_overlay = enabled;
                w.setStyleMask(mask(&self.options));
                configure_titlebar(w, &self.options);
                self.sync_titlebar();
            }
            SetDecorations(value) => {
                self.options.decorations = value;
                w.setStyleMask(mask(&self.options));
                configure_titlebar(w, &self.options);
                self.sync_titlebar();
            }
            SetWindowLevel(value) => w.setLevel(level(value)),
            StartDragging => {
                // The shell requests a drag only after crossing the movement threshold.
                let start = self.view().ivars().drag_start.take();
                if let Some(event) = start
                    && event.windowNumber() == w.windowNumber()
                {
                    w.performWindowDragWithEvent(&event);
                }
            }
            Show => {
                if w.isMiniaturized() {
                    w.deminiaturize(None);
                }
                self.show();
            }
            SetMaximized(_) | SetFullscreen(_) => {}
        }
        self.dirty = true;
    }
    pub fn metrics(&self, key: Key) -> WindowMetrics {
        let physical = self.surface.surface_size();
        let rect = self.native.frame();
        let size = self.view().bounds().size;
        WindowMetrics {
            window_key: key,
            physical_width: physical.width,
            physical_height: physical.height,
            logical_width: size.width.round() as u32,
            logical_height: size.height.round() as u32,
            scale_factor: self.surface.scale_factor(),
            focused: self.native.isKeyWindow(),
            color_scheme: Some(
                if self
                    .native
                    .effectiveAppearance()
                    .name()
                    .to_string()
                    .contains("Dark")
                {
                    plico_renderer::ColorScheme::Dark
                } else {
                    plico_renderer::ColorScheme::Light
                },
            ),
            maximized: self.maximized(),
            fullscreen: self.fullscreen(),
            titlebar_overlay: self.options.titlebar_overlay && self.options.decorations,
            occluded: self.occluded(),
            outer_x: Some(rect.origin.x.round() as i32),
            outer_y: Some(
                (desktop_top(self.native.mtm()) - rect.origin.y - rect.size.height).round() as i32,
            ),
            ..Default::default()
        }
    }

    pub fn tick(
        &mut self,
        key: Key,
        host: &mut dyn Host,
        wake: &WakeCallback,
    ) -> Result<bool, Whatever> {
        self.collect();
        if self.view().ivars().close.replace(false) {
            return Ok(true);
        }
        self.dirty |= self.frame.maintain(host)?;
        let mut m = self.metrics(key);
        host.update_metrics(&mut m);
        let changed = self.previous.is_none_or(|p| p.occluded != m.occluded);
        let rebind = self.view().ivars().rebind.replace(false);
        if changed {
            self.frame.set_occluded(m.occluded);
        }
        if rebind || changed && self.previous.is_some() {
            self.clock.take();
            if !m.occluded {
                self.clock = crate::macos_frame_clock::NativeFrameClock::new(
                    self.surface.as_ref(),
                    self.frame.signal(wake.clone()),
                );
            }
            self.dirty = true;
        }
        if self.previous != Some(m) {
            self.previous = Some(m);
            host.dispatch(UiEvent::WindowMetrics(m));
            self.dirty = true;
        }
        let mut consume = false;
        let view = self.surface.view();
        for e in self.events.0.drain(..) {
            use plico_renderer::{DropAction, NativeDragEvent as Drag, NativeDragOutcome};
            let hover = match &e.event {
                UiEvent::NativeDrag(Drag::Hover(o)) => Some(o.id),
                _ => None,
            };
            if std::mem::take(&mut consume)
                && matches!(
                    e.event,
                    UiEvent::TextInput(_) | UiEvent::Ime(plico_renderer::ImeEvent::Commit(_))
                )
            {
                continue;
            }
            let down = matches!(&e.event,UiEvent::Key(k) if k.phase==KeyPhase::Down);
            let Some(r) = e.dispatch(host, &mut self.frame.text)? else {
                continue;
            };
            if let Some(id) = hover {
                let accepted = r.native_drop.is_some_and(|answer| {
                    answer.actions.contains(&DropAction::Copy) && !answer.formats.is_empty()
                });
                view.ivars().drag.accepted.set(accepted.then_some(id));
            }
            if let Some(req) = r.start_native_drag
                && view
                    .start_drag(&req, self.frame.drag_pixels(host, &req))
                    .is_none()
            {
                self.dirty |= host
                    .dispatch(UiEvent::NativeDrag(Drag::Finished {
                        id: req.id,
                        outcome: NativeDragOutcome::Failed(
                            "AppKit requires a mouse press and supported pasteboard data".into(),
                        ),
                    }))
                    .request_redraw;
            }
            consume = down && r.consume_key_text;
            if let Some(request) = r.clipboard {
                input::clipboard(host, request);
                self.dirty = true;
            }
            self.dirty |= r.request_redraw;
        }
        let mut commands = Vec::new();
        self.dirty |= host.poll(&mut commands);
        let src = host.source();
        let mut demand = FrameDemand::new(src, self.dirty, FrameGate::Open);
        demand.continuous |= self.frame.presentation_deferred();
        if let Some(clock) = &self.clock {
            demand.gate = if clock.frame_ready(!m.occluded && demand.continuous) {
                FrameGate::DisplayTick
            } else {
                FrameGate::AwaitDisplay
            };
        }
        if !m.occluded && self.frame.ready(demand) {
            if let Some(clock) = &self.clock {
                let (serial, observed_at) = clock.tick_sample();
                let gpu = self.frame.prepare_surface(
                    host,
                    self.surface.clone(),
                    self.options.background.requires_alpha(),
                    wake,
                )?;
                gpu.set_presentation_clock(
                    Some(plico_wgpu::PresentationTick {
                        serial,
                        observed_at,
                    }),
                    clock.refresh_interval(),
                );
                clock.consume();
            }
            let result = self.frame.draw(
                host,
                self.surface.clone(),
                self.options.background.requires_alpha(),
                m,
                wake,
            )?;
            // A transaction deferred to the next display tick must keep the
            // link running even when the source has no continuous animation.
            let waiting = self.frame.presentation_deferred();
            self.dirty = matches!(result, Present::Deferred) && !waiting;
            self.dirty |= host.poll(&mut commands);
            if let Some(clock) = &self.clock {
                clock.frame_ready(waiting || host.source().has_anim());
            }
        }
        self.view().sync(host);
        for command in commands {
            self.command(command);
        }
        Ok(self.view().ivars().close.replace(false) || host.exiting())
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        self.clock.take();
        self.native.setDelegate(None);
        if let Some(owner) = self.native.sheetParent() {
            owner.endSheet(&self.native);
        }
        if let Some(parent) = self.native.parentWindow() {
            parent.removeChildWindow(&self.native);
        }
        self.native.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_titlebar_keeps_the_native_frame_only_when_requested() {
        let options = WindowOptions::new().decorations(false);
        let overlay = NSWindowStyleMask::Titled | NSWindowStyleMask::FullSizeContentView;
        assert!(!mask(&options).intersects(overlay));
        assert!(mask(&options.titlebar_overlay(true)).contains(overlay));
        assert!(!mask(&WindowOptions::new()).contains(NSWindowStyleMask::FullSizeContentView));
    }
}
