use super::*;

impl App {
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn custom_resize_direction(&self) -> Option<ResizeDirection> {
        (self.window_options.resizable
            && !self.window_options.decorations
            && !self.window_metrics.maximized)
            .then(|| {
                let shell = self.state.as_ref()?;
                let (width, height) = shell.logical_size();
                resize_direction_at(
                    self.pointer_position,
                    f64::from(width),
                    f64::from(height),
                    CUSTOM_DECORATION_RESIZE_BORDER,
                    self.window_options.effective_resize_edges(),
                )
            })?
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn sync_pointer_cursor(&self) {
        let Some(shell) = self.state.as_ref() else {
            return;
        };
        let cursor = if let Some(direction) = self.custom_resize_direction() {
            CursorIcon::from(direction)
        } else {
            match self.source.pointer_cursor() {
                CursorStyle::Hidden => {
                    shell.window().set_cursor_visible(false);
                    return;
                }
                CursorStyle::Default => CursorIcon::Default,
                CursorStyle::Pointer => CursorIcon::Pointer,
                CursorStyle::Text => CursorIcon::Text,
                CursorStyle::Crosshair => CursorIcon::Crosshair,
                CursorStyle::Move => CursorIcon::Move,
                CursorStyle::Grab => CursorIcon::Grab,
                CursorStyle::Grabbing => CursorIcon::Grabbing,
                CursorStyle::Wait => CursorIcon::Wait,
                CursorStyle::NotAllowed => CursorIcon::NotAllowed,
                CursorStyle::EwResize => CursorIcon::EwResize,
                CursorStyle::NsResize => CursorIcon::NsResize,
            }
        };
        shell.window().set_cursor(Cursor::Icon(cursor));
        shell.window().set_cursor_visible(true);
    }
    pub(super) fn dispatch_focus_change(&mut self, focused: bool) {
        if !focused {
            #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
            {
                self.pending_window_drag = None;
            }
            #[cfg(all(any(target_os = "windows", target_os = "linux"), feature = "wgpu"))]
            {
                self.last_titlebar_click = None;
            }
            let active = self
                .pointer_states
                .drain()
                .filter_map(|(_, state)| (state.1 != 0).then_some(state))
                .collect::<Vec<_>>();
            self.pointer_buttons = 0;
            for (position, _, properties) in active {
                self.dispatch_event(UiEvent::Pointer(PointerEvent {
                    phase: PointerPhase::Cancel,
                    position,
                    button: None,
                    buttons: 0,
                    modifiers: self.modifiers,
                    properties,
                }));
            }
            // Some platforms do not send matching key/modifier releases after
            // deactivation. Never carry those physical states into the next
            // focus session.
            self.set_modifiers(Modifiers::default());
        }
        self.dispatch_event(UiEvent::Focus(focused));
    }

    pub(super) fn set_modifiers(&mut self, modifiers: Modifiers) {
        if self.modifiers == modifiers {
            return;
        }
        self.modifiers = modifiers;
        self.dispatch_event(UiEvent::ModifiersChanged(modifiers));
    }

    /// Construct a single-window application using default window options.
    pub fn new(source: Box<dyn FrameSource>) -> Self {
        Self::with_options(source, WindowOptions::default())
    }

    /// Construct a single-window application with an initial logical size.
    pub fn with_size(source: Box<dyn FrameSource>, width: u32, height: u32) -> Self {
        Self::with_options(
            source,
            WindowOptions::new().initial_inner_size(width, height),
        )
    }

    /// Construct a single-window application with explicit native options.
    pub fn with_options(source: Box<dyn FrameSource>, window_options: WindowOptions) -> Self {
        Self::with_services(source, window_options, DesktopServices::new())
    }

    /// Install only the selected services on this window.
    pub fn with_services(
        source: Box<dyn FrameSource>,
        window_options: WindowOptions,
        services: DesktopServices,
    ) -> Self {
        let window_options = window_options.normalized();
        let (effect_completion_tx, effect_completion_rx) = std::sync::mpsc::channel();
        Self {
            services,
            window_key: crate::initial_window_resource_key(0),
            source,
            embedded_views: None,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            state: None,
            window_options,
            window_title: None,
            window_metrics: WindowMetrics::default(),
            modifiers: Modifiers::default(),
            #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
            pending_window_drag: None,
            #[cfg(all(any(target_os = "windows", target_os = "linux"), feature = "wgpu"))]
            last_titlebar_click: None,
            pointer_buttons: 0,
            pointer_position: Point { x: 0.0, y: 0.0 },
            pointer_states: HashMap::new(),
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            ime_requested: false,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            ime_enabled: false,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            outgoing_drag: None,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            incoming_drags: HashMap::new(),
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            ime_composing: false,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            ime_state: None,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            startup_error: Arc::new(Mutex::new(None)),
            frame_stats: FrameStats::default(),
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            present_retry_pending: false,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            gpu_recovery: Default::default(),
            #[cfg(any(not(target_os = "linux"), feature = "system-clipboard"))]
            clipboard: None,
            #[cfg(all(target_os = "linux", feature = "wgpu"))]
            selection: None,
            pending_windows: Vec::new(),
            #[cfg(all(
                any(target_os = "linux", target_os = "windows", target_os = "macos"),
                feature = "wgpu"
            ))]
            native_host: None,
            pending_window_commands: Vec::new(),
            pending_extension_effects: Vec::new(),
            pending_modal_effects: FuturesUnordered::new(),
            effect_completion_tx,
            effect_completion_rx,
            wake_callback: None,
            close_requested: false,
            application_exit_requested: false,
            application_relaunch_requested: false,
            lifecycle: WindowLifecycle::visible(),
            force_semantics: false,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            scheduled_frame_deadline: None,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            skipped_present_deadline: None,
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            multi_click_settings: None,
            hud_metrics: None,
            inline_hud: PerformanceHud::inline_from_environment(),
            #[cfg(feature = "recording")]
            recording: crate::window_recording::WindowRecording::from_environment(),
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn ensure_surface(&mut self, event_loop: &dyn ActiveEventLoop) -> Option<WindowId> {
        if let Some(shell) = &self.state {
            return Some(shell.window().id());
        }
        match self.create_surface(event_loop) {
            Ok(id) => Some(id),
            Err(error) => {
                *self
                    .startup_error
                    .lock()
                    .expect("startup error mutex poisoned") = Some(error);
                event_loop.exit();
                None
            }
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn create_surface(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
    ) -> crate::Result<WindowId> {
        let mut shell = Shell::create(event_loop, &self.window_options)?;
        if let Some(title) = &self.window_title {
            shell.set_title(title);
        }
        if let Some(wake) = self.wake_callback.clone() {
            shell.renderer.set_surface_wake(wake);
        }
        self.source.set_gpu_context(shell.renderer.gpu_context());
        let window = shell.window().clone();
        self.state = Some(shell);
        self.sync_multi_click_settings();
        self.sync_window_metrics();
        window.request_redraw();
        Ok(window.id())
    }

    pub(super) fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.source.set_wake_callback(wake.clone());
        self.wake_callback = Some(wake);
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn sync_multi_click_settings(&mut self) {
        if self.state.is_some() {
            let settings = plico_renderer::MultiClickSettings::default();
            if self.multi_click_settings != Some(settings) {
                self.source.set_multi_click_settings(settings);
                self.multi_click_settings = Some(settings);
            }
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn sync_window_metrics(&mut self) {
        self.sync_window_metrics_with_occlusion(self.window_metrics.occluded);
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn sync_window_metrics_with_occlusion(&mut self, occluded: bool) {
        let Some(shell) = self.state.as_ref() else {
            return;
        };
        let (surface_width, surface_height) = shell.size();
        let (logical_width, logical_height) = shell.logical_size();
        let physical_width = surface_width.max(1);
        let physical_height = surface_height.max(1);
        let preferences = plico_renderer::DisplayPreferences::default();
        let outer_position = shell.window().outer_position().ok();
        let edges = shell.window().safe_area();
        let next = WindowMetrics {
            window_key: self.window_key,
            logical_width,
            logical_height,
            physical_width,
            physical_height,
            scale_factor: shell.scale_factor(),
            safe_area: Default::default(),
            maximized: shell.is_maximized(),
            fullscreen: shell.window().fullscreen().is_some(),
            tiled_edges: plico_renderer::WindowResizeEdges::empty(),
            focused: shell.window().has_focus(),
            outer_x: outer_position.map(|position| position.x),
            outer_y: outer_position.map(|position| position.y),
            occluded,
            color_scheme: shell.window().theme().map(|theme| match theme {
                winit::window::Theme::Light => crate::ColorScheme::Light,
                winit::window::Theme::Dark => crate::ColorScheme::Dark,
            }),
            reduced_motion: preferences.reduce_motion,
            reduced_transparency: preferences.reduce_transparency,
            high_contrast: preferences.high_contrast,
        }
        .with_physical_safe_area([edges.top, edges.right, edges.bottom, edges.left]);
        if next != self.window_metrics {
            self.window_metrics = next;
            self.dispatch_event(UiEvent::WindowMetrics(next));
        }
    }

    /// Build one frame into `shell.scene` from the source. Returns
    /// `(node_count, build_frame_ms, scene_ms)` so the caller can fold the
    /// timings (plus its own present timing) into the EMA perf stats.
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn build(
        shell: &mut Shell,
        source: &mut dyn FrameSource,
        parent: u64,
    ) -> crate::Result<(usize, f64, f64)> {
        shell.renderer.configure_text(&mut shell.tcx)?;
        let (w, h) = shell.logical_size();
        let scale = shell.scale_factor();
        // Ignore work outside render_frame, especially the previous inline HUD.
        shell.tcx.take_text_stats();
        let timings = {
            #[cfg(feature = "profiling")]
            let span = tracing::trace_span!(target: "plico::perf", "frame.build");
            #[cfg(feature = "profiling")]
            let _guard = span.enter();
            let mut phase = crate::telemetry::span("frame", "build.cpu");
            phase.attribute("parent", parent);
            let result = source
                .render_frame(&mut shell.scene, &mut shell.tcx, (w, h), scale)
                .map_err(|source| crate::Error::Frame { source })?;
            phase.text_routes(shell.tcx.text_stats());
            result
        };
        // A rejected native layout has already been shaped and painted with Parley.
        // Only actual scene submission errors should abort presentation.
        let _ = shell.tcx.take_native_paragraph_error();
        Ok(timings)
    }
}
