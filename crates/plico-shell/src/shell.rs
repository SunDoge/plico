//! Reusable window + Vello GPU backend + scene + text context.
//!
//! Extracted from the app so multiple hosts share one windowing setup. A host
//! provides a [`plico_renderer::source::FrameSource`] that fills the scene each frame;
//! [`Shell`] handles presentation + vsync + resize.

#![warn(missing_docs)]

use snafu::ResultExt;
use std::sync::Arc;

use peniko::Color;
use plico_renderer::Scene;
use raw_window_handle::HasWindowHandle;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

use crate::accessibility::AccessibilityState;
use crate::window_backdrop::WindowBackdrop;
use crate::window_renderer::WindowRenderer;
use plico_renderer::source::{WindowInputMode, WindowLevel, WindowOptions};
use plico_renderer::text::TextContext;

/// Native rendering resources owned by one live window.
pub struct Shell {
    _backdrop: WindowBackdrop,
    /// Platform window handle.
    pub window: Arc<dyn Window>,
    /// Selected graphics consumer for this window.
    pub(crate) renderer: WindowRenderer,
    /// Current physical render size.
    surface_size: [u32; 2],
    corner_radius: u32,
    requested_corner_radius: u32,
    decorations: bool,
    has_shadow: bool,
    linux_csd: bool,
    min_content_size: Option<(u32, u32)>,
    max_content_size: Option<(u32, u32)>,
    deferred_show: bool,
    #[cfg(target_os = "linux")]
    preferences: crate::linux_preferences::NativePreferences,
    presentation_error: Option<String>,
    /// Reused backend-neutral application scene for the current frame.
    pub scene: Scene,
    /// Shared text shaping and retained glyph resources.
    pub tcx: TextContext,
    /// Platform accessibility adapter for the window.
    pub accessibility: AccessibilityState,
}

fn native_level(level: WindowLevel) -> winit::window::WindowLevel {
    match level {
        WindowLevel::AlwaysOnBottom => winit::window::WindowLevel::AlwaysOnBottom,
        WindowLevel::Normal => winit::window::WindowLevel::Normal,
        WindowLevel::AlwaysOnTop => winit::window::WindowLevel::AlwaysOnTop,
    }
}

impl Shell {
    pub(crate) fn set_title(&mut self, title: &str) {
        self.window.set_title(title);
        self.accessibility.set_title(title);
        self.accessibility.publish_root(self.window.as_ref());
    }

    pub(crate) fn set_window_level(&self, level: WindowLevel) {
        self.window().set_window_level(native_level(level));
    }

    pub(crate) fn gpu_context(&self) -> Option<plico_renderer::source::GpuContext> {
        self.renderer.gpu_context()
    }

    pub(crate) fn set_decorations(&mut self, decorations: bool, requested_corner_radius: u32) {
        let content_size = self.logical_size();
        self.window.set_decorations(decorations);
        self.decorations = decorations;
        self.requested_corner_radius = requested_corner_radius;
        self.corner_radius =
            crate::window_frame::client_corner_radius(requested_corner_radius, decorations);
        let inset = self.client_frame_inset();
        self.sync_surface_size_constraints(inset);
        let _ = self.window.request_surface_size(
            winit::dpi::LogicalSize::new(
                f64::from(content_size.0) + inset * 2.,
                f64::from(content_size.1) + inset * 2.,
            )
            .into(),
        );
        self.window.request_redraw();
    }

    fn sync_surface_size_constraints(&self, inset: f64) {
        let framed = |(width, height): (u32, u32)| {
            winit::dpi::LogicalSize::new(
                f64::from(width) + inset * 2.,
                f64::from(height) + inset * 2.,
            )
            .into()
        };
        self.window
            .set_min_surface_size(self.min_content_size.map(framed));
        self.window
            .set_max_surface_size(self.max_content_size.map(framed));
    }

    pub(crate) fn client_frame_inset(&self) -> f64 {
        if cfg!(target_os = "linux")
            && self.linux_csd
            && !self.decorations
            && !self.is_maximized()
            && self.window.fullscreen().is_none()
        {
            crate::window_frame::LINUX_CSD_INSET
        } else {
            0.
        }
    }

    pub(crate) fn content_offset(&self) -> [f64; 2] {
        let inset = self.client_frame_inset();
        [inset, inset]
    }

    /// Create the window, selected graphics backend and a fresh
    /// [`TextContext`]. Returns a typed error when any window/GPU step fails.
    pub fn create(
        event_loop: &dyn ActiveEventLoop,
        options: &WindowOptions,
    ) -> crate::Result<Shell> {
        Self::create_with_attributes(event_loop, options, |attrs| attrs)
    }

    pub(crate) fn create_with_attributes(
        event_loop: &dyn ActiveEventLoop,
        options: &WindowOptions,
        configure: impl FnOnce(WindowAttributes) -> WindowAttributes,
    ) -> crate::Result<Shell> {
        let options = options.clone().normalized();
        let corner_radius =
            crate::window_frame::client_corner_radius(options.corner_radius, options.decorations);
        let client_frame_inset = if cfg!(target_os = "linux")
            && options.linux_csd
            && !options.decorations
            && !options.maximized
            && !options.fullscreen
        {
            crate::window_frame::LINUX_CSD_INSET
        } else {
            0.
        };
        let transparent = options.background.requires_alpha()
            || corner_radius > 0
            || cfg!(target_os = "linux") && options.linux_csd;
        let framed_size = |(width, height): (u32, u32)| {
            (
                f64::from(width) + client_frame_inset * 2.,
                f64::from(height) + client_frame_inset * 2.,
            )
        };
        let initial_surface_size = framed_size(options.initial_inner_size);
        let level = native_level(options.window_level);
        let mut attrs = WindowAttributes::default()
            .with_title(options.title.clone())
            .with_visible(false)
            .with_active(options.activate_on_show)
            .with_resizable(options.resizable)
            .with_decorations(options.decorations)
            .with_transparent(transparent)
            .with_window_level(level)
            .with_surface_size(winit::dpi::LogicalSize::new(
                initial_surface_size.0,
                initial_surface_size.1,
            ));
        if let Some((size, pixels)) = options.icon.as_ref().and_then(|icon| icon.rgba())
            && let Ok(icon) = winit::icon::RgbaIcon::new(pixels.to_vec(), size, size)
        {
            attrs = attrs.with_window_icon(Some(icon.into()));
        }
        if let Some((x, y)) = options.initial_position {
            attrs = attrs.with_position(winit::dpi::LogicalPosition::new(x, y));
        }
        if options.maximized {
            attrs = attrs.with_maximized(true);
        }
        if options.fullscreen {
            attrs = attrs.with_fullscreen(Some(winit::monitor::Fullscreen::Borderless(None)));
        }
        if let Some((width, height)) = options.min_inner_size {
            let (width, height) = framed_size((width, height));
            attrs = attrs.with_min_surface_size(winit::dpi::LogicalSize::new(width, height));
        }
        if let Some((width, height)) = options.max_inner_size {
            let (width, height) = framed_size((width, height));
            attrs = attrs.with_max_surface_size(winit::dpi::LogicalSize::new(width, height));
        }
        if options.centered
            && let Some(monitor) = event_loop
                .primary_monitor()
                .or_else(|| event_loop.available_monitors().next())
            && let (Some(origin), Some(mode)) = (monitor.position(), monitor.current_video_mode())
        {
            let scale = monitor.scale_factor().max(f64::EPSILON);
            let width = (initial_surface_size.0 * scale).round() as i32;
            let height = (initial_surface_size.1 * scale).round() as i32;
            let size = mode.size();
            attrs = attrs.with_position(winit::dpi::PhysicalPosition::new(
                origin.x + (size.width as i32 - width).max(0) / 2,
                origin.y + (size.height as i32 - height).max(0) / 2,
            ));
        }

        let window: Arc<dyn Window> = {
            let _span =
                tracing::trace_span!(target: "plico::perf::startup", "startup.window").entered();
            Arc::from(
                event_loop
                    .create_window(configure(attrs))
                    .context(crate::error::CreateWindowSnafu)?,
            )
        };
        let physical_size = window.surface_size();
        let accessibility = AccessibilityState::new(window.clone(), options.title.clone());
        if options.input_mode == WindowInputMode::Passthrough
            && let Err(error) = window.set_cursor_hittest(false)
        {
            tracing::warn!(?error, "pointer passthrough is unavailable for this window");
        }
        let surface_width = physical_size.width.max(1);
        let surface_height = physical_size.height.max(1);
        let mut renderer = {
            let _span =
                tracing::trace_span!(target: "plico::perf::startup", "startup.renderer").entered();
            WindowRenderer::new(window.clone(), transparent, surface_width, surface_height)?
        };
        let mut tcx = {
            let _span =
                tracing::trace_span!(target: "plico::perf::startup", "startup.font_context")
                    .entered();
            TextContext::new()
        };
        {
            let _span =
                tracing::trace_span!(target: "plico::perf::startup", "startup.text_backend")
                    .entered();
            renderer.configure_text(&mut tcx)?;
        }
        tracing::info!(
            text_backend = tcx.raster_backend_name(),
            "Window text layout initialized"
        );
        let backdrop = WindowBackdrop::install(&window, &options);
        let deferred_show = renderer.defers_initial_show();
        if !deferred_show {
            window.set_visible(true);
            // X11 window managers can ignore _NET_WM_STATE requests issued
            // before a hidden window is mapped. Repeat explicit levels only.
            #[cfg(target_os = "linux")]
            if options.window_level != WindowLevel::Normal {
                window.set_window_level(level);
            }
        }

        Ok(Shell {
            _backdrop: backdrop,
            window,
            corner_radius,
            requested_corner_radius: options.corner_radius,
            decorations: options.decorations,
            has_shadow: options.has_shadow,
            linux_csd: options.linux_csd,
            min_content_size: options.min_inner_size,
            max_content_size: options.max_inner_size,
            deferred_show,
            #[cfg(target_os = "linux")]
            preferences: Default::default(),
            presentation_error: None,
            renderer,
            surface_size: [surface_width, surface_height],
            scene: Scene::new(),
            tcx,
            accessibility,
        })
    }

    pub(crate) fn start_window_drag(&mut self) -> bool {
        match self.window.drag_window() {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(?error, "native window manager rejected window drag");
                false
            }
        }
    }

    pub(crate) fn multi_click_settings(&self) -> plico_renderer::MultiClickSettings {
        Default::default()
    }

    pub(crate) fn display_preferences(&self) -> plico_renderer::DisplayPreferences {
        Default::default()
    }
    pub(crate) fn observe_native_events(&mut self, _wake: plico_renderer::WakeCallback) {
        self.renderer.set_surface_wake(_wake.clone());
        #[cfg(target_os = "linux")]
        self.preferences.observe(_wake);
    }
    pub(crate) fn animation_frame_ready(&self, _continuous: bool) -> bool {
        true
    }
    pub(crate) fn presentation_deferred(&self) -> bool {
        self.renderer.presentation_deferred()
    }
    pub(crate) fn presentation_waits_for_display(&self) -> bool {
        false
    }
    pub(crate) fn presentation_deadline(&self) -> Option<std::time::Instant> {
        self.renderer.presentation_deadline()
    }
    pub(crate) fn take_surface_ready(&self) -> bool {
        self.renderer.take_surface_ready()
    }
    pub(crate) fn refresh_display_preferences(&mut self) -> bool {
        false
    }

    /// Current surface size (w,h).
    pub fn size(&self) -> (u32, u32) {
        (self.surface_size[0], self.surface_size[1])
    }

    /// Resize the physical render surface; zero-sized requests are ignored.
    pub fn resize(&mut self, width: u32, height: u32) {
        if self.resize_surface(width, height) {
            self.window.request_redraw();
        }
    }
    fn resize_surface(&mut self, width: u32, height: u32) -> bool {
        if width == 0 || height == 0 || self.surface_size == [width, height] {
            return false;
        }
        self.surface_size = [width, height];
        self.renderer.resize(width, height);
        true
    }

    /// Synchronize native extent before building scene/IME geometry, including
    /// DPI events whose queued SurfaceResized notification has not arrived yet.
    pub(crate) fn sync_surface_size(&mut self) -> bool {
        let size = self.window.surface_size();
        // A frame/scale handler is already going to paint this geometry; do
        // not enqueue another redraw just for discovering the current extent.
        self.resize_surface(size.width, size.height)
    }
    /// Current physical-pixels-per-logical-pixel scale reported by the window.
    pub fn scale_factor(&self) -> f64 {
        self.window.scale_factor().max(f64::EPSILON)
    }

    /// Query maximize state without changing native window styles.
    pub fn is_maximized(&self) -> bool {
        self.window.is_maximized()
    }

    /// Set or clear borderless fullscreen on the primary monitor.
    ///
    /// Winit exposes exclusive video modes too; Plico deliberately uses the
    /// borderless variant so desktop shortcuts and multi-monitor movement keep
    /// working. Platforms may ignore the request while the window is not yet
    /// visible.
    pub fn set_fullscreen(&self, fullscreen: bool) {
        self.window
            .set_fullscreen(fullscreen.then_some(winit::monitor::Fullscreen::Borderless(None)));
    }

    /// CSS/layout viewport in logical pixels; the surface remains physical.
    pub(crate) fn surface_logical_size(&self) -> (u32, u32) {
        let (width, height) = self.size();
        let scale = self.scale_factor();
        (
            (width as f64 / scale).ceil().max(1.0) as u32,
            (height as f64 / scale).ceil().max(1.0) as u32,
        )
    }

    /// Current logical application content size, excluding a Linux CSD frame.
    pub fn logical_size(&self) -> (u32, u32) {
        let (width, height) = self.surface_logical_size();
        let inset = self.client_frame_inset();
        (
            (f64::from(width) - inset * 2.).ceil().max(1.0) as u32,
            (f64::from(height) - inset * 2.).ceil().max(1.0) as u32,
        )
    }

    /// Apply client-area rounding after scene/HUD assembly, before screenshots.
    pub fn prepare_window_frame(&mut self, base_color: Color) -> Color {
        let client_inset = self.client_frame_inset();
        if client_inset > 0. {
            let scale = self.scale_factor();
            return crate::window_frame::decorate_linux_client_scene(
                &mut self.scene,
                self.surface_size,
                client_inset,
                f64::from(self.requested_corner_radius),
                scale,
                base_color,
                self.has_shadow,
            );
        }
        let radius = if self.is_maximized() {
            0
        } else {
            self.corner_radius
        };
        let radius = f64::from(radius) * self.scale_factor();
        crate::window_frame::clip_window_frame(
            &mut self.scene,
            self.surface_size,
            radius,
            base_color,
        )
    }

    pub(crate) fn publish_semantics(
        &mut self,
        snapshot: Option<Arc<plico_renderer::SemanticSnapshot>>,
    ) {
        let offset = self.content_offset();
        self.accessibility
            .set_snapshot_with_offset(snapshot, offset);
        self.accessibility.publish_root(self.window.as_ref());
    }

    /// Accept [`Self::scene`], returning true for presentation or an unchanged-frame skip.
    pub fn present(&mut self, base_color: Color) -> bool {
        self.accessibility.publish_root(self.window.as_ref());
        let result = self
            .renderer
            .present(&mut self.scene, base_color, self.deferred_show);
        if self.deferred_show && self.window.is_visible() == Some(true) {
            self.deferred_show = false;
        }
        match result {
            Ok(presented) => {
                self.presentation_error = None;
                presented
            }
            Err(error) => {
                let message = error.to_string();
                if self.presentation_error.as_deref() != Some(message.as_str()) {
                    crate::telemetry::report_error("window presentation failed", &error);
                    self.presentation_error = Some(message);
                }
                false
            }
        }
    }

    pub(crate) fn initial_show_pending(&self) -> bool {
        self.deferred_show
    }
    pub(crate) fn initial_show_error(&self) -> Option<String> {
        self.deferred_show
            .then(|| self.presentation_error.clone())
            .flatten()
    }

    pub(crate) fn damage_coverage(&self) -> Option<f64> {
        self.renderer.damage_coverage()
    }

    pub(crate) fn frame_budget(&self) -> Option<plico_renderer::FrameBudgetSample> {
        self.renderer.frame_budget()
    }

    pub(crate) fn surface_acquire_pending(&self) -> bool {
        self.renderer.surface_acquire_pending()
    }
    pub(crate) fn present_skipped(&self) -> bool {
        self.renderer.present_skipped()
    }
    pub(crate) fn invalidate_presentation(&mut self) {
        self.renderer.invalidate_presentation();
    }
    pub(crate) fn maintain(&mut self, now: std::time::Instant) -> Option<std::time::Instant> {
        self.renderer.maintain(now)
    }
    pub(crate) fn prepare_hide(&mut self) {
        self.animation_frame_ready(false);
        self.renderer.prepare_hide();
    }
    pub(crate) fn trim_gpu_cache(&mut self) {
        self.renderer.trim_gpu_cache();
    }
    pub(crate) fn set_occluded(&mut self, occluded: bool, now: std::time::Instant) {
        self.renderer.set_occluded(occluded, now);
    }

    /// Borrow the platform window.
    pub fn window(&self) -> &Arc<dyn Window> {
        &self.window
    }
    pub(crate) fn raw_window_handle(
        &self,
    ) -> Result<raw_window_handle::RawWindowHandle, raw_window_handle::HandleError> {
        self.window.window_handle().map(|handle| handle.as_raw())
    }
    /// Mutably borrow shared text shaping resources.
    pub fn tcx_mut(&mut self) -> &mut TextContext {
        &mut self.tcx
    }
    /// Mutably borrow the frame's retained Wabou paint scene.
    pub fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }
}
