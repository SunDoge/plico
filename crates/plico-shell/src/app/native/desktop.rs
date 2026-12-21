use super::*;
use std::{
    cell::Cell,
    sync::atomic::{AtomicBool, Ordering},
};
type Key = WindowResourceKey;

pub(in crate::app) struct Desktop {
    pub(super) services: DesktopServices,
    pub(in crate::app) driver: Box<dyn plico_window::Driver>,
    pub(in crate::app) apps: HashMap<Key, App>,
    pub(in crate::app) hidden: HashMap<Key, App>,
    pub(in crate::app) exit: Cell<bool>,
    keys: SlotMap<WindowSlotKey, ()>,
    factory: Option<FrameSourceFactory>,
    semantics: bool,
    relaunch: bool,
    #[cfg(not(target_os = "macos"))]
    pub(super) popup: Option<super::menu::Popup>,
    #[cfg(all(target_os = "linux", feature = "dialogs"))]
    pub(super) dialogs: HashMap<Key, super::dialog::Active>,
    hud: Option<(Key, Key)>,
}
fn failure(error: snafu::Whatever) -> crate::Error {
    crate::Error::NativeWindow {
        message: snafu::Report::from_error(error).to_string(),
    }
}
#[cfg(target_os = "linux")]
fn connect() -> Result<Box<dyn plico_window::Driver>, snafu::Whatever> {
    #[cfg(feature = "wayland")]
    if super::wayland_session() {
        return Ok(Box::new(plico_window_wayland::WaylandLoop::connect()?));
    }
    #[cfg(feature = "x11")]
    return Ok(Box::new(plico_window_x11::X11Loop::connect()?));
    #[cfg(not(feature = "x11"))]
    snafu::whatever!("no supported display available (X11 driver not compiled)")
}
#[cfg(target_os = "windows")]
fn connect() -> Result<Box<dyn plico_window::Driver>, snafu::Whatever> {
    Ok(Box::new(plico_window_win32::Win32Loop::connect()?))
}
#[cfg(target_os = "macos")]
fn connect() -> Result<Box<dyn plico_window::Driver>, snafu::Whatever> {
    Ok(Box::new(plico_window_appkit::AppKitLoop::connect()?))
}
pub(in crate::app) fn run(
    windows: Vec<(Box<dyn FrameSource>, WindowOptions)>,
    mut options: EventLoopOptions,
    services: DesktopServices,
) -> crate::Result<RunOutcome> {
    let mut d = Desktop {
        services,
        driver: connect().map_err(failure)?,
        apps: HashMap::new(),
        hidden: HashMap::new(),
        exit: Cell::new(false),
        keys: SlotMap::with_key(),
        factory: options.factory,
        semantics: options.extensions.iter().any(|e| e.requires_semantics()),
        relaunch: false,
        #[cfg(not(target_os = "macos"))]
        popup: None,
        #[cfg(all(target_os = "linux", feature = "dialogs"))]
        dialogs: HashMap::new(),
        hud: None,
    };
    for (source, window) in windows {
        let key = d.reserve();
        d.mount(key, source, window)?;
    }
    if let Some(metrics) = HudMetrics::from_environment() {
        let metrics = Rc::new(RefCell::new(metrics));
        let owner = crate::initial_window_resource_key(0);
        let key = d.reserve();
        let options = HudSource::window_options();
        #[cfg(target_os = "linux")]
        let options = if super::wayland_session() {
            options
                .decorations(false)
                .input_mode(plico_renderer::WindowInputMode::Passthrough)
        } else {
            options
        };
        d.mount(key, Box::new(HudSource(metrics.clone())), options)?;
        d.driver.place_top_right(key, 24);
        d.apps.get_mut(&owner).unwrap().hud_metrics = Some(metrics);
        d.hud = Some((owner, key));
    }
    // Extension effects can target any window, including one whose own
    // source has not been woken. Keep this separate from display ticks.
    let global = Arc::new(AtomicBool::new(!options.extensions.is_empty()));
    let signal = global.clone();
    let wake = d.driver.wake();
    let extension_wake: WakeCallback = Arc::new(move || {
        signal.store(true, Ordering::Release);
        wake();
    });
    let mut initialized = 0;
    let result = (|| {
        for ext in &mut options.extensions {
            initialized += 1;
            ext.initialize_with_context(extension_wake.clone(), &mut d.context())
                .map_err(|message| crate::Error::Extension { message })?;
        }
        d.drive(&mut options.extensions, &global)
    })();
    #[cfg(not(target_os = "macos"))]
    if let Some(menu) = d.services.native.menu {
        (menu.dismiss)(&mut d);
    }
    for ext in options.extensions[..initialized].iter_mut().rev() {
        ext.shutdown(&mut d.context());
    }
    for app in d.apps.values_mut().chain(d.hidden.values_mut()) {
        if let Some(mut views) = app.embedded_views.take() {
            views.hide();
        }
        app.source.set_gpu_context(None);
        app.set_wake_callback(Arc::new(|| {}));
        app.native_host = None;
    }
    result?;
    Ok(if d.relaunch {
        RunOutcome::Relaunch
    } else {
        RunOutcome::Exit
    })
}
impl Desktop {
    pub(super) fn reserve(&mut self) -> Key {
        Key::from_packed(self.keys.insert(()).data().as_ffi()).expect("valid slot")
    }
    pub(super) fn release(&mut self, key: Key) {
        self.keys
            .remove(WindowSlotKey::from(KeyData::from_ffi(key.into_packed())));
    }
    fn mount(
        &mut self,
        key: Key,
        source: Box<dyn FrameSource>,
        opts: WindowOptions,
    ) -> crate::Result<()> {
        self.driver.open(key, opts.clone()).map_err(failure)?;
        self.attach(key, source, opts);
        Ok(())
    }
    pub(super) fn attach(&mut self, key: Key, source: Box<dyn FrameSource>, opts: WindowOptions) {
        let mut app = App::with_services(source, opts, self.services);
        app.window_key = key;
        app.window_metrics.window_key = key;
        app.native_host = Some(Services::attach(self.driver.as_ref(), &mut app));
        app.force_semantics = self.semantics;
        app.source.set_semantics_enabled(self.semantics);
        #[cfg(target_os = "macos")]
        app.source
            .set_multi_click_settings(crate::macos_input::multi_click_settings());
        app.set_wake_callback(self.driver.window_wake(key));
        app.dispatch_event(UiEvent::AppLifecycle(AppLifecycleEvent::Resumed));
        self.apps.insert(key, app);
    }
    fn context(&mut self) -> ExtensionContext<'_> {
        ExtensionContext { host: self }
    }
    pub(in crate::app) fn primary(&mut self) -> Option<&mut App> {
        let key = crate::initial_window_resource_key(0);
        self.apps
            .get_mut(&key)
            .or_else(|| self.hidden.get_mut(&key))
    }
    pub(in crate::app) fn arm_window_drag(&mut self, key: Key) -> bool {
        #[cfg(not(target_os = "macos"))]
        if self.popup.as_ref().is_some_and(|popup| popup.key == key) {
            return false;
        }
        self.apps.get_mut(&key).is_some_and(App::arm_window_drag)
    }

    pub(in crate::app) fn screenshot(
        &mut self,
        key: Key,
        path: &std::path::Path,
    ) -> Result<(), String> {
        let (size, pixels) = self.driver.capture(key)?;
        let img = rgba(size, pixels)?;
        crate::renderer::save_png(&img, &path.to_string_lossy()).map_err(|e| e.to_string())
    }
    pub(in crate::app) fn hide(&mut self, key: Key) -> bool {
        #[cfg(all(target_os = "linux", feature = "dialogs"))]
        if self
            .services
            .native
            .dialogs
            .is_some_and(|dialogs| (dialogs.close)(self, key))
        {
            return true;
        }
        #[cfg(all(target_os = "linux", feature = "dialogs"))]
        if let Some(dialogs) = self.services.native.dialogs {
            (dialogs.cancel)(self, key);
        }
        #[cfg(not(target_os = "macos"))]
        if let Some(menu) = self.services.native.menu {
            (menu.dismiss_related)(self, key);
        }
        let Some(mut app) = self.apps.remove(&key) else {
            return self.hidden.contains_key(&key);
        };
        app.lifecycle
            .transition(WindowIntent::Hide, WindowCapabilities::default());
        if let Some(views) = &mut app.embedded_views {
            views.hide();
            if views.surface_bound() {
                app.embedded_views = None;
                app.source.set_embedded_view_underlays(&[]);
                app.source.set_embedded_view_tab_stops(&[]);
            } else {
                views.sync_tab_stops(app.source.as_mut());
            }
        }
        let m = app.window_metrics;
        if let Some(size) = self.driver.windowed_size(key) {
            app.window_options.initial_inner_size = size;
        } else if m.physical_width > 0 && !m.maximized && !m.fullscreen {
            app.window_options.initial_inner_size = (m.logical_width, m.logical_height);
        }
        let mode = self
            .driver
            .window_mode(key)
            .unwrap_or(plico_window::WindowMode {
                maximized: m.maximized,
                fullscreen: m.fullscreen,
            });
        app.window_options.maximized = mode.maximized;
        app.window_options.fullscreen = mode.fullscreen;
        app.native_host = None;
        app.dispatch_native_teardown(self.driver.remove(key));
        app.dispatch_event(UiEvent::AppLifecycle(AppLifecycleEvent::Suspended));
        app.source.set_gpu_context(None);
        #[cfg(all(target_os = "linux", any(feature = "clipboard", feature = "wayland")))]
        if let Some(c) = &mut app.selection {
            c.cancel_paste();
        }
        app.pending_window_drag = None;
        app.pointer_states.clear();
        app.pointer_buttons = 0;
        self.hidden.insert(key, app);
        true
    }
    pub(in crate::app) fn show(&mut self, key: Key, token: Option<&str>) -> bool {
        let Some(mut app) = self.hidden.remove(&key) else {
            self.driver.request_redraw(key);
            if !token.is_some_and(|t| self.driver.activate_with_token(key, t)) {
                self.driver.command(key, WindowCommand::Show);
            }
            return self.apps.contains_key(&key);
        };
        if let Err(err) = self.driver.open(key, app.window_options.clone()) {
            tracing::warn!(?err, "failed to recreate native surface");
            self.hidden.insert(key, app);
            return false;
        }
        if self.hud.is_some_and(|(_, hud)| hud == key) {
            self.driver.place_top_right(key, 24);
        }
        if let Some(title) = &app.window_title {
            self.driver
                .command(key, WindowCommand::SetTitle(title.clone()));
        }
        #[cfg(all(target_os = "linux", feature = "linux-webview"))]
        if let Some(views) = &mut app.embedded_views {
            views.set_dialog_parent(self.driver.dialog_parent(key));
        }
        app.native_host = Some(Services::attach(self.driver.as_ref(), &mut app));
        if !token.is_some_and(|token| self.driver.activate_with_token(key, token))
            && app.window_options.activate_on_show
        {
            self.driver.command(key, WindowCommand::Show);
        }
        app.set_wake_callback(self.driver.window_wake(key));
        app.window_metrics.physical_width = 0;
        app.window_metrics.physical_height = 0;
        app.lifecycle
            .transition(WindowIntent::Show, WindowCapabilities::default());
        app.dispatch_event(UiEvent::AppLifecycle(AppLifecycleEvent::Resumed));
        self.apps.insert(key, app);
        true
    }
    fn close(&mut self, key: Key, extensions: &mut [Box<dyn ShellExtension>]) {
        #[cfg(all(target_os = "linux", feature = "dialogs"))]
        if self
            .services
            .native
            .dialogs
            .is_some_and(|dialogs| (dialogs.close)(self, key))
        {
            return;
        }
        #[cfg(not(target_os = "macos"))]
        if let Some(menu) = self.services.native.menu
            && self.popup.as_ref().is_some_and(|p| p.key == key)
        {
            (menu.dismiss)(self);
            return;
        }
        if self
            .apps
            .get_mut(&key)
            .or_else(|| self.hidden.get_mut(&key))
            .is_some_and(|app| app.source.close_requested())
            || extensions
                .iter_mut()
                .any(|e| e.close_requested(key, &mut self.context()))
        {
            self.driver.request_redraw(key);
            return;
        }
        #[cfg(not(target_os = "macos"))]
        if let Some(menu) = self.services.native.menu {
            (menu.dismiss_related)(self, key);
        }
        #[cfg(all(target_os = "linux", feature = "dialogs"))]
        if let Some(dialogs) = self.services.native.dialogs {
            (dialogs.cancel)(self, key);
        }
        if let Some(mut app) = self.apps.remove(&key).or_else(|| self.hidden.remove(&key)) {
            if let Some(mut views) = app.embedded_views.take() {
                views.hide();
            }
            app.source.set_gpu_context(None);
            app.set_wake_callback(Arc::new(|| {}));
            app.native_host = None;
            self.driver.remove(key);
            self.release(key);
            if let Some((owner, hud)) = self.hud {
                if key == owner {
                    self.hud = None;
                    self.apps.remove(&hud);
                    self.driver.remove(hud);
                    self.release(hud);
                } else if key == hud {
                    self.hud = None;
                    if let Some(a) = self
                        .apps
                        .get_mut(&owner)
                        .or_else(|| self.hidden.get_mut(&owner))
                    {
                        a.hud_metrics = None;
                    }
                }
            }
        }
    }

    fn drive(
        &mut self,
        extensions: &mut [Box<dyn ShellExtension>],
        global: &AtomicBool,
    ) -> crate::Result<()> {
        let mut keys = Vec::new();
        let mut commands = Vec::new();
        let mut effects = Vec::new();
        let mut creates = Vec::new();
        while !self.exit.get() && !self.keys.is_empty() {
            let mut wait = self
                .apps
                .iter()
                .filter_map(|(&k, a)| self.driver.timeout(k, a.source.as_ref()))
                .min();
            #[cfg(not(target_os = "macos"))]
            if let Some(menu) = self.services.native.menu
                && let Some(delay) = (menu.poll)(self, Instant::now())
            {
                wait = Some(wait.map_or(delay, |w| w.min(delay)));
            }
            if let Some((owner, hud)) = self.hud
                && let Some(m) = self.apps.get(&owner).and_then(|a| a.hud_metrics.as_ref())
            {
                let now = Instant::now();
                match m.borrow_mut().poll(now) {
                    Ok(true) => {
                        self.driver.request_redraw(hud);
                        wait = Some(std::time::Duration::ZERO);
                    }
                    Ok(false) => {}
                    Err(at) => {
                        let t = at.saturating_duration_since(now);
                        wait = Some(wait.map_or(t, |w| w.min(t)));
                    }
                }
            }
            self.driver
                .dispatch_with_hosts(wait, &mut self.apps)
                .map_err(failure)?;
            for event in self.driver.application_events() {
                let primary = crate::initial_window_resource_key(0);
                let key = if self.apps.contains_key(&primary) || self.hidden.contains_key(&primary)
                {
                    primary
                } else if let Some(&key) = self.apps.keys().chain(self.hidden.keys()).next() {
                    key
                } else {
                    continue;
                };
                if !matches!(event, UiEvent::Reopen { visible: true }) {
                    if self.hidden.contains_key(&key) {
                        self.show(key, None);
                    } else {
                        self.driver.command(key, WindowCommand::Show);
                    }
                }
                if let Some(app) = self.apps.get_mut(&key) {
                    app.dispatch_event(event);
                    self.driver.request_redraw(key);
                }
            }
            for ext in &mut *extensions {
                ext.poll(&mut self.context());
            }
            #[cfg(not(target_os = "macos"))]
            if let Some(menu) = self.services.native.menu {
                (menu.input)(self);
            }
            // Ignore idle siblings, including high-frequency display wakes
            // belonging to another window. Global integrations can still
            // request explicit redraws through the extension context.
            let all = global.swap(false, Ordering::AcqRel);
            keys.extend(self.apps.iter().filter_map(|(&key, app)| {
                (all || self.driver.needs_tick(key, app.source.as_ref())
                    || app.embedded_views.is_some())
                .then_some(key)
            }));
            for key in keys.drain(..) {
                if !extensions.is_empty()
                    && !self
                        .apps
                        .get(&key)
                        .and_then(|app| app.native_host.as_ref())
                        .is_some_and(|s| s.modal_filter.is_some())
                {
                    self.observe_input(key, extensions);
                }
                let Some(app) = self.apps.get_mut(&key) else {
                    continue;
                };
                app.update_nominal_refresh(self.driver.monitor_refresh_millihertz(key));
                let metrics = app.window_metrics;
                let close = self.driver.tick(key, app).map_err(failure)?;
                if metrics != app.window_metrics {
                    for ext in &mut *extensions {
                        ext.window_metrics_changed(key, &mut self.context());
                    }
                }
                if close {
                    self.close(key, extensions);
                }
            }
            for app in self.hidden.values_mut() {
                app.poll_background_work();
            }
            #[cfg(all(target_os = "linux", feature = "dialogs"))]
            if let Some(dialogs) = self.services.native.dialogs {
                (dialogs.poll)(self);
            }
            for app in self.apps.values_mut().chain(self.hidden.values_mut()) {
                let key = app.window_key;
                commands.append(&mut app.pending_window_commands);
                effects.extend(
                    app.pending_extension_effects
                        .drain(..)
                        .map(|req| (key, req)),
                );
                creates.extend(app.pending_windows.drain(..).map(|req| (key, req)));
                self.relaunch |= app.application_relaunch_requested;
                if app.exiting() {
                    self.exit.set(true);
                }
            }
            for (key, request) in effects.drain(..) {
                if !extensions
                    .iter_mut()
                    .any(|e| e.submit_effect(&request, &mut self.context()))
                {
                    if let crate::EffectPayload::ContextMenuShow(menu) = &request.payload
                        && let Some(hooks) = self.services.native.menu
                    {
                        (hooks.open)(self, key, request.id, menu);
                        continue;
                    }
                    self.complete(
                        key,
                        request.id,
                        request.payload.op(),
                        crate::EffectResult::Error {
                            code: crate::EffectErrorCode::Unsupported,
                            message: format!("Unhandled native effect {:?}", request.payload.op()),
                        },
                    );
                }
            }
            for (owner, request) in creates.drain(..) {
                let result = self.create(request.options);
                self.complete(owner, request.id, request.op, result);
            }
            for (key, cmd) in commands.drain(..) {
                match cmd {
                    WindowCommand::Close => self.close(key, extensions),
                    WindowCommand::Show => {
                        self.show(key, None);
                    }
                    _ => {
                        if let Some(app) = self
                            .apps
                            .get_mut(&key)
                            .or_else(|| self.hidden.get_mut(&key))
                        {
                            apply_window_command(app, cmd.clone());
                        }
                        self.driver
                            .command_with_hosts(key, cmd, &mut self.apps)
                            .map_err(failure)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn complete(
        &mut self,
        key: Key,
        id: crate::EffectId,
        op: crate::EffectOp,
        result: crate::EffectResult,
    ) {
        if let Some(app) = self
            .apps
            .get_mut(&key)
            .or_else(|| self.hidden.get_mut(&key))
        {
            app.source
                .complete_effect(crate::EffectCompletion { id, op, result });
            self.driver.request_redraw(key);
        }
    }
    fn create(&mut self, options: WindowOptions) -> crate::EffectResult {
        let Some(factory) = self.factory.clone() else {
            return crate::EffectResult::Error {
                code: crate::EffectErrorCode::Unsupported,
                message: "No window source factory".into(),
            };
        };
        let key = self.reserve();
        match factory(key, &options)
            .and_then(|s| self.mount(key, s, options).map_err(|e| e.to_string()))
        {
            Ok(()) => crate::EffectResult::Window(key),
            Err(message) => {
                self.release(key);
                crate::EffectResult::Error {
                    code: crate::EffectErrorCode::PlatformFailure,
                    message,
                }
            }
        }
    }
    fn observe_input(&mut self, key: Key, extensions: &mut [Box<dyn ShellExtension>]) {
        let mut i = 0;
        while let Some(packet) = self.driver.events(key).and_then(|q| q.0.get(i)) {
            i += 1;
            let UiEvent::Pointer(p) = &packet.event else {
                continue;
            };
            let (button, phase, position) = (p.button, p.phase, p.position);
            for ext in &mut *extensions {
                let context = &mut self.context();
                match phase {
                    PointerPhase::Enter | PointerPhase::Move => {
                        ext.pointer_moved(key, position, context)
                    }
                    PointerPhase::Leave => ext.pointer_left(key, context),
                    _ if button
                        .is_some_and(|b| ext.pointer_button(key, b, phase, position, context)) =>
                    {
                        if let Some(q) = self.driver.events(key)
                            && i <= q.0.len()
                        {
                            i -= 1;
                            q.0.remove(i);
                        }
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
}

pub(super) fn rgba([w, h]: [u32; 2], mut pixels: Vec<u8>) -> Result<image::RgbaImage, String> {
    crate::renderer::unpremultiply(&mut pixels);
    image::RgbaImage::from_raw(w, h, pixels).ok_or_else(|| "Invalid capture size".into())
}
