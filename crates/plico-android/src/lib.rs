//! Android Activity host for a Plico frame source.
#![cfg(target_os = "android")]

pub use android_activity::AndroidApp;
use android_activity::{MainEvent, PollEvent};
use plico_renderer::{
    FrameSource, Modifiers, Point, PointerButton, PointerEvent, PointerId, PointerPhase,
    PointerProperties, PointerType, Scene, TextContext, UiEvent, WindowMetrics,
};
use plico_wgpu::SurfaceHost;
use plico_wgpu::WgpuWindow;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
mod input;
mod surface;
use surface::Surface;
struct Host<S> {
    activity: activity::Events,
    system_insets: [u32; 4],
    dark_bar_icons: Option<bool>,
    reduced_motion: bool,
    editor: ime::Editor,
    legacy_ime: bool,
    app: AndroidApp,
    metrics: Option<WindowMetrics>,
    source: S,
    touches: std::collections::HashMap<PointerId, PointerEvent>,
    text: TextContext,
    scene: Scene,

    surface: Option<(WgpuWindow, Arc<Surface>)>,
    dirty: bool,
    resumed: bool,
    focused: bool,
    exit: bool,
    keyboard: bool,
    accent: Option<char>,
}

mod activity;
mod clipboard;
mod haptics;
mod ime;
mod links;

fn content_viewport(app: &AndroidApp, window: &Surface) -> [u32; 4] {
    let rect = app.content_rect();
    let size = window.surface_size();
    let left = (rect.left.max(0) as u32).min(size.width);
    let top = (rect.top.max(0) as u32).min(size.height);
    let width = (rect.right.max(0) as u32)
        .min(size.width)
        .saturating_sub(left);
    let height = (rect.bottom.max(0) as u32)
        .min(size.height)
        .saturating_sub(top);
    if width > 0 && height > 0 {
        [left, top, width, height]
    } else {
        [0, 0, size.width, size.height]
    }
}

impl<S: FrameSource> Host<S> {
    fn commit_back(&mut self) {
        // A click may have opened an overlay since the previous presentation.
        if self.source.prepare_for_event(&mut self.text).is_err() {
            return;
        }
        if self.source.system_back() {
            self.dirty = true;
        } else {
            activity::background(&self.app);
        }
    }
    fn effects(&mut self) {
        let mut completed = false;
        while let Some(request) = self.source.take_effect() {
            use plico_renderer::platform::{
                EffectCompletion, EffectErrorCode, EffectPayload, EffectResult,
            };
            let op = request.payload.op();
            let result = match request.payload {
                EffectPayload::ClipboardRead => clipboard::text(&self.app, None)
                    .map(EffectResult::ClipboardText)
                    .unwrap_or_else(clipboard::failure),
                EffectPayload::ClipboardWrite { text } => clipboard::text(&self.app, Some(&text))
                    .map(|_| EffectResult::Unit)
                    .unwrap_or_else(clipboard::failure),
                EffectPayload::Haptic { feedback } => match haptics::play(&self.app, feedback) {
                    Ok(()) => EffectResult::Unit,
                    Err(error) => EffectResult::Error {
                        code: EffectErrorCode::PlatformFailure,
                        message: format!("Android haptic feedback failed: {error}"),
                    },
                },
                EffectPayload::OpenUrl { url } => {
                    match plico_renderer::platform::allowed_external_url(&url) {
                        Some(url) if links::open(&self.app, url.as_str()).is_ok() => {
                            EffectResult::Unit
                        }
                        Some(_) => EffectResult::Error {
                            code: EffectErrorCode::PlatformFailure,
                            message: "Android could not open the URL".into(),
                        },
                        None => EffectResult::Error {
                            code: EffectErrorCode::InvalidRequest,
                            message: "refused unsafe external URL".into(),
                        },
                    }
                }
                EffectPayload::WindowControl {
                    window_id: None,
                    command: plico_renderer::WindowCommand::Close,
                }
                | EffectPayload::ApplicationExit => {
                    self.exit = true;
                    EffectResult::Unit
                }
                EffectPayload::AppDirsResolve(dirs) => EffectResult::AppDirectories(dirs),
                EffectPayload::Invalid { message, .. } => EffectResult::Error {
                    code: EffectErrorCode::InvalidRequest,
                    message,
                },
                _ => EffectResult::Error {
                    code: EffectErrorCode::Unsupported,
                    message: format!("Android host does not implement {op:?}"),
                },
            };
            self.source.complete_effect(EffectCompletion {
                id: request.id,
                op,
                result,
            });
            completed = true;
        }
        self.dirty |= completed;
    }
    fn wake(&mut self) {
        while let Some(event) = self.activity.take() {
            match event {
                activity::Event::Back => self.commit_back(),
                activity::Event::BackGesture(phase) => {
                    if phase == plico_renderer::BackGesture::Started
                        && self.source.prepare_for_event(&mut self.text).is_err()
                    {
                        continue;
                    }
                    if self
                        .source
                        .handle_event(UiEvent::BackGesture(phase))
                        .request_redraw
                    {
                        self.dirty = true;
                    }
                }
                activity::Event::ReducedMotion(reduced) => {
                    self.reduced_motion = reduced;
                    self.dirty = true;
                }
                activity::Event::SafeArea(insets) => {
                    self.system_insets = insets;
                    self.dirty = true;
                }
            }
        }

        for event in self.editor.drain() {
            self.source.handle_event(UiEvent::Ime(event));
        }
        self.source.poll_async();
    }
    fn draw(&mut self) -> plico_wgpu::Result<()> {
        let Some((renderer, window)) = &mut self.surface else {
            return Ok(());
        };
        let [left, top, width, height] = content_viewport(&self.app, window);
        let size = window.surface_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        renderer.resize(size.width, size.height);
        let scale = window.scale_factor();
        let logical = size.to_logical::<u32>(scale);
        // Older NativeActivity configurations inset the content rectangle.
        // Edge-to-edge windows expose system overlays through WindowInsets.
        let legacy = [
            top,
            size.width.saturating_sub(left + width),
            size.height.saturating_sub(top + height),
            left,
        ];
        let metrics = WindowMetrics {
            physical_width: size.width,
            physical_height: size.height,
            logical_width: logical.width,
            logical_height: logical.height,
            scale_factor: scale,
            focused: self.focused,
            reduced_motion: self.reduced_motion,
            ..Default::default()
        }
        .with_physical_safe_area(std::array::from_fn(|i| {
            legacy[i].max(self.system_insets[i])
        }));
        if self.metrics != Some(metrics) {
            self.source.handle_event(UiEvent::WindowMetrics(metrics));
            self.metrics = Some(metrics);
        }
        self.source
            .render_frame(
                &mut self.scene,
                &mut self.text,
                (logical.width, logical.height),
                scale,
            )
            .expect("build Android frame");
        let background = self.source.base_color();
        self.dirty = !renderer.present(&self.scene, background)?;
        // Match Theme::is_dark without requiring the host to know the view type.
        let [r, g, b, alpha] = background.components;
        let dark_icons = 0.2126 * r + 0.7152 * g + 0.0722 * b >= 0.5;
        if alpha == 1. && self.dark_bar_icons != Some(dark_icons) {
            activity::system_bar_icons(&self.app, dark_icons);
            self.dark_bar_icons = Some(dark_icons);
        }
        let state = self.source.ime_state();
        let wants_keyboard = state.is_some();
        if !self.legacy_ime && self.editor.update(&self.app, state).is_err() {
            self.legacy_ime = true;
        }
        if self.legacy_ime && wants_keyboard != self.keyboard {
            self.keyboard = wants_keyboard;
            if wants_keyboard {
                self.app.show_soft_input(false)
            } else {
                self.app.hide_soft_input(false)
            }
        }
        self.dirty |= self.source.has_anim();
        Ok(())
    }
    fn detach(&mut self) {
        self.cancel();
        self.source.set_gpu_context(None);
        self.surface = None;
        self.metrics = None;
    }
    fn event(
        &mut self,
        event: PollEvent<'_>,
        wake: &plico_renderer::WakeCallback,
    ) -> plico_wgpu::Result<()> {
        use plico_renderer::AppLifecycleEvent;
        let PollEvent::Main(event) = event else {
            return Ok(());
        };
        match event {
            MainEvent::InitWindow { .. } => {
                if let Some(native) = self.app.native_window() {
                    let window = Arc::new(Surface(native, self.app.clone()));
                    let mut renderer = WgpuWindow::from_host(window.clone(), false)?;
                    renderer.set_surface_wake(wake.clone());
                    self.source.set_gpu_context(renderer.gpu_context());
                    self.surface = Some((renderer, window));
                    self.dirty = true;
                }
            }
            MainEvent::TerminateWindow { .. } => self.detach(),
            MainEvent::InputAvailable => self.input(),
            MainEvent::WindowResized { .. }
            | MainEvent::ContentRectChanged { .. }
            | MainEvent::InsetsChanged { .. }
            | MainEvent::ConfigChanged { .. }
            | MainEvent::RedrawNeeded { .. } => self.dirty = true,
            MainEvent::GainedFocus | MainEvent::LostFocus => {
                self.focused = matches!(event, MainEvent::GainedFocus);
                if !self.focused {
                    self.cancel();
                }
                self.source.handle_event(UiEvent::Focus(self.focused));
                self.dirty = true;
            }
            MainEvent::Resume { .. } => {
                self.resumed = true;
                self.dirty = true;
                self.source
                    .handle_event(UiEvent::AppLifecycle(AppLifecycleEvent::Resumed));
            }
            MainEvent::Pause => {
                self.resumed = false;
                self.cancel();
                self.source
                    .handle_event(UiEvent::AppLifecycle(AppLifecycleEvent::Suspended));
            }
            MainEvent::LowMemory => {
                self.text.clear_caches();
                if let Some((renderer, _)) = &mut self.surface {
                    renderer.trim_gpu_cache();
                }
                self.source.handle_event(UiEvent::AppLifecycle(
                    plico_renderer::AppLifecycleEvent::MemoryWarning,
                ));
            }

            MainEvent::Destroy => {
                self.detach();
                self.exit = true;
            }
            _ => {}
        }
        Ok(())
    }
}
pub fn run(app: AndroidApp, mut source: impl FrameSource + 'static) -> plico_wgpu::Result<()> {
    let _permissions = plico_permissionflow::android::install(app.clone());
    let waker = app.create_waker();
    // ALooper_pollOnce can return another event instead of POLL_WAKE.
    // Track pending work independently so a simultaneous vsync cannot lose it.
    let pending = Arc::new(AtomicBool::new(false));
    let token = pending.clone();
    let wake: plico_renderer::WakeCallback = Arc::new(move || {
        if !token.swap(true, Ordering::Release) {
            waker.wake();
        }
    });
    source.set_wake_callback(wake.clone());
    let mut host = Host {
        activity: activity::Events::install(&app, wake.clone()),
        system_insets: [0; 4],
        dark_bar_icons: None,
        reduced_motion: false,
        editor: ime::Editor::new(wake.clone()),
        legacy_ime: false,
        dirty: false,
        focused: false,
        resumed: false,
        exit: false,
        keyboard: false,
        accent: None,
        app: app.clone(),
        source,
        metrics: None,
        touches: Default::default(),
        text: TextContext::new(),
        scene: Scene::new(),
        surface: None,
    };
    let mut scheduled = false;
    while !host.exit {
        let active = host.resumed && host.surface.is_some();
        let delay = host
            .source
            .animation_deadline()
            .map(|t| t.saturating_duration_since(std::time::Instant::now()));
        if active && delay.is_some_and(|d| d.is_zero()) {
            host.dirty = true;
        }
        if active && host.dirty && !scheduled {
            surface::schedule();
            scheduled = true;
        }
        if surface::take_tick() {
            scheduled = false;
            if active && host.dirty {
                host.dirty = false;
                host.draw()?;
                host.effects();
            }
            continue;
        }
        let mut result = Ok(());
        app.poll_events(if active && !scheduled { delay } else { None }, |event| {
            if result.is_ok() {
                result = host.event(event, &wake);
            }
        });
        result?;
        if pending.swap(false, Ordering::Acquire) {
            host.wake();
            host.dirty = true;
        }
        host.effects();
    }
    Ok(())
}
