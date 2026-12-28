//! Reusable window + wgpu backend + scene + text context.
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

use crate::{accessibility::AccessibilityState, window_renderer::WindowRenderer};
use plico_renderer::source::{WindowInputMode, WindowLevel, WindowOptions};
use plico_renderer::text::TextContext;

/// Native rendering resources owned by one live window.
pub struct Shell {
    /// Platform window handle.
    pub window: Arc<dyn Window>,
    /// Selected graphics consumer for this window.
    pub(crate) renderer: WindowRenderer,
    /// Current physical render size.
    surface_size: [u32; 2],
    corner_radius: u32,
    min_content_size: Option<(u32, u32)>,
    max_content_size: Option<(u32, u32)>,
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

fn surface_size((width, height): (u32, u32)) -> winit::dpi::Size {
    winit::dpi::LogicalSize::new(f64::from(width), f64::from(height)).into()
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

    pub(crate) fn set_decorations(&mut self, decorations: bool, requested_corner_radius: u32) {
        let content_size = self.logical_size();
        self.window.set_decorations(decorations);
        self.corner_radius = requested_corner_radius;
        self.window
            .set_min_surface_size(self.min_content_size.map(surface_size));
        self.window
            .set_max_surface_size(self.max_content_size.map(surface_size));
        let _ = self.window.request_surface_size(surface_size(content_size));
        self.window.request_redraw();
    }

    /// Create the window, selected graphics backend and a fresh
    /// [`TextContext`]. Returns a typed error when any window/GPU step fails.
    pub fn create(
        event_loop: &dyn ActiveEventLoop,
        options: &WindowOptions,
    ) -> crate::Result<Shell> {
        let options = options.clone().normalized();
        let corner_radius = options.corner_radius;
        let transparent = options.background.requires_alpha() || corner_radius > 0;
        let (width, height) = options.initial_inner_size;
        let initial_surface_size = (f64::from(width), f64::from(height));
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
        if let Some(size) = options.min_inner_size {
            attrs = attrs.with_min_surface_size(surface_size(size));
        }
        if let Some(size) = options.max_inner_size {
            attrs = attrs.with_max_surface_size(surface_size(size));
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
                    .create_window(attrs)
                    .context(crate::error::CreateWindowSnafu)?,
            )
        };
        let physical_size = window.surface_size();
        #[cfg(target_os = "android")]
        use winit::platform::android::ActiveEventLoopExtAndroid;
        let accessibility = AccessibilityState::new(
            window.clone(),
            options.title.clone(),
            #[cfg(target_os = "android")]
            event_loop.android_app(),
        );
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
        window.set_visible(true);

        Ok(Shell {
            window,
            corner_radius,
            min_content_size: options.min_inner_size,
            max_content_size: options.max_inner_size,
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
    pub fn logical_size(&self) -> (u32, u32) {
        let (width, height) = self.size();
        let scale = self.scale_factor();
        (
            (width as f64 / scale).ceil().max(1.0) as u32,
            (height as f64 / scale).ceil().max(1.0) as u32,
        )
    }

    /// Apply client-area rounding after scene/HUD assembly, before screenshots.
    pub fn prepare_window_frame(&mut self, base_color: Color) -> Color {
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
        self.accessibility.set_snapshot(snapshot);
        self.accessibility.publish_root(self.window.as_ref());
    }

    /// Accept [`Self::scene`], returning true for presentation or an unchanged-frame skip.
    pub fn present(&mut self, base_color: Color) -> bool {
        self.accessibility.publish_root(self.window.as_ref());
        match self.renderer.present(&mut self.scene, base_color) {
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
