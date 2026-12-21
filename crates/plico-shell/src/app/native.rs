//! Native desktop adapter and application services.
mod desktop;
mod hooks;
pub(super) use hooks::Hooks;
#[cfg(all(target_os = "linux", feature = "dialogs"))]
pub(super) mod dialog;
#[cfg(all(target_os = "linux", feature = "linux-dbus"))]
mod idle;
#[cfg(not(target_os = "macos"))]
mod menu;
use super::*;
pub(super) use desktop::{Desktop, run};
use plico_window::Host;

#[cfg(target_os = "linux")]
pub(super) fn wayland_session() -> bool {
    let set = |key: &str| std::env::var_os(key).is_some_and(|v| !v.is_empty());
    cfg!(feature = "wayland") && (set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET"))
}
pub(super) struct Services {
    #[cfg(all(target_os = "linux", feature = "dialogs"))]
    pub(super) dialog_parent: Option<plico_window::DialogParent>,
    #[cfg(all(target_os = "linux", feature = "dialogs"))]
    pub(super) dialogs: dialog::Queue,
    pub(super) modal_filter: Option<fn(UiEvent) -> Option<UiEvent>>,
    #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
    idle: Option<idle::PortalInhibit>,
    #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
    preferences: crate::linux_preferences::NativePreferences,
    #[cfg(any(target_os = "macos", all(target_os = "windows", feature = "dialogs")))]
    pub(super) dialog_parent: Option<Arc<dyn plico_wgpu::SurfaceHost>>,
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    pub(super) redraw: Rc<std::cell::Cell<bool>>,
    #[cfg(target_os = "macos")]
    preferences: crate::macos_preferences::NativePreferences,
    #[cfg(target_os = "macos")]
    frame: crate::macos_window_frame::NativeWindowFrame,
    #[cfg(target_os = "macos")]
    _backdrop: crate::window_backdrop::WindowBackdrop,
    #[cfg(target_os = "macos")]
    pub(super) input: crate::macos_input::NativeInput,
    access: Option<Box<dyn hooks::Access>>,
    nominal_refresh: Option<u32>,
    refresh_changed_at: Instant,
    #[cfg(feature = "profiling")]
    probe: Option<crate::frame_recorder::Frame>,
    #[cfg(feature = "recording")]
    sequence: u64,
}
impl Services {
    pub(super) fn attach(driver: &dyn plico_window::Driver, app: &mut App) -> Box<Self> {
        #[cfg(all(target_os = "linux", any(feature = "clipboard", feature = "wayland")))]
        if app.services.clipboard.is_some() {
            app.selection = driver
                .clipboard(app.window_key)
                .map(clipboard::native::Client::new);
        }
        #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
        let mut preferences = crate::linux_preferences::NativePreferences::default();
        #[cfg(target_os = "macos")]
        let mut preferences = crate::macos_preferences::NativePreferences::default();
        #[cfg(any(all(target_os = "linux", feature = "linux-dbus"), target_os = "macos"))]
        if let Some(observe) = app.services.native.preferences {
            observe(&mut preferences, driver.window_wake(app.window_key));
        }
        #[cfg(target_os = "linux")]
        #[cfg(any(feature = "dialogs", feature = "linux-dbus"))]
        let dialog_parent = driver.dialog_parent(app.window_key);
        #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
        let idle = dialog_parent
            .clone()
            .filter(|_| {
                app.services.native.idle.is_some() && !driver.supports_display_idle_inhibition()
            })
            .map(idle::PortalInhibit::new);
        #[cfg(any(target_os = "macos", all(target_os = "windows", feature = "dialogs")))]
        let dialog_parent = driver.surface_parent(app.window_key);
        Box::new(Self {
            #[cfg(all(target_os = "linux", feature = "dialogs"))]
            dialog_parent,
            #[cfg(all(target_os = "linux", feature = "dialogs"))]
            dialogs: Default::default(),
            modal_filter: None,
            #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
            idle,
            #[cfg(any(all(target_os = "linux", feature = "linux-dbus"), target_os = "macos"))]
            preferences,
            #[cfg(target_os = "macos")]
            frame: Default::default(),
            #[cfg(target_os = "macos")]
            input: Default::default(),
            #[cfg(target_os = "macos")]
            _backdrop: crate::window_backdrop::WindowBackdrop::install(
                dialog_parent.as_ref().expect("mounted AppKit surface"),
                &app.window_options,
            ),
            #[cfg(any(target_os = "macos", all(target_os = "windows", feature = "dialogs")))]
            dialog_parent,
            #[cfg(any(target_os = "windows", target_os = "macos"))]
            redraw: Rc::default(),
            access: app.services.native.access.map(|attach| attach(driver, app)),
            nominal_refresh: driver.monitor_refresh_millihertz(app.window_key),
            refresh_changed_at: Instant::now(),
            #[cfg(feature = "profiling")]
            probe: None,
            #[cfg(feature = "recording")]
            sequence: 0,
        })
    }
}
impl App {
    pub(super) fn dispatch_native_teardown(&mut self, events: plico_window::WindowEvents) {
        self.pointer_buttons = 0;
        for packet in events.0 {
            match &packet.event {
                // The shell emits one final focus loss and clears its modifiers
                // even if a driver has no teardown events.
                UiEvent::Focus(false) | UiEvent::ModifiersChanged(_) => continue,
                UiEvent::Pointer(pointer) if pointer.phase == PointerPhase::Cancel => {
                    self.pointer_states.remove(&pointer.properties.id);
                }
                _ => {}
            }
            self.dispatch_event(packet.event);
        }
        self.dispatch_focus_change(false);
    }

    fn update_nominal_refresh(&mut self, refresh: Option<u32>) {
        if let Some(native) = &mut self.native_host
            && native.nominal_refresh != refresh
        {
            native.nominal_refresh = refresh;
            native.refresh_changed_at = Instant::now();
            self.frame_stats.display_refresh_hz = refresh.map(|rate| f64::from(rate) / 1000.);
            self.source.set_presentation_lead(std::time::Duration::ZERO);
        }
    }

    pub(super) fn sync_native_accessibility_title(&mut self) {
        if let Some(access) = self.native_host.as_mut().and_then(|s| s.access.as_mut()) {
            access.title(
                self.window_title
                    .as_deref()
                    .unwrap_or(&self.window_options.title),
                self.window_metrics,
            );
        }
    }

    fn dispatch_native_input(
        &mut self,
        event: UiEvent,
        start_move: &mut dyn FnMut(PointerProperties) -> bool,
        ime_client: Option<u64>,
    ) -> EventResponse {
        #[cfg(target_os = "linux")]
        let event = if let Some(filter) = self.native_host.as_ref().and_then(|s| s.modal_filter) {
            let Some(event) = filter(event) else {
                return EventResponse {
                    handled: true,
                    consume_key_text: true,
                    ..Default::default()
                };
            };
            event
        } else {
            event
        };
        #[cfg(feature = "recording")]
        if let UiEvent::Key(key) = &event
            && key.key == "F9"
            && key.modifiers == (Modifiers::CONTROL | Modifiers::SHIFT)
            && self.recording.enabled()
        {
            if key.phase == plico_renderer::KeyPhase::Down && !key.repeat {
                self.recording.toggle([
                    self.window_metrics.physical_width,
                    self.window_metrics.physical_height,
                ]);
            }
            return EventResponse::handled();
        }
        #[cfg(all(target_os = "linux", feature = "linux-webview"))]
        if self
            .embedded_views
            .as_mut()
            .is_some_and(|v| v.input(&event, ime_client))
        {
            return EventResponse {
                handled: true,
                ..Default::default()
            };
        }
        #[cfg(target_os = "windows")]
        if self
            .embedded_views
            .as_mut()
            .is_some_and(|v| v.window_event(&event, self.modifiers, self.pointer_buttons))
        {
            return EventResponse {
                handled: true,
                ..Default::default()
            };
        }
        if matches!(event, UiEvent::Ime(plico_renderer::ImeEvent::Disabled))
            && ime_client.is_some_and(|client| {
                !self
                    .source
                    .ime_state()
                    .is_some_and(|state| state.client_id == client)
            })
        {
            return EventResponse::IGNORED;
        }
        if let UiEvent::Focus(focused) = &event
            && let Some(s) = &mut self.native_host
        {
            if let Some(access) = &mut s.access {
                access.focus(*focused);
            }
            self.dispatch_focus_change(*focused);
            return EventResponse {
                request_redraw: true,
                ..Default::default()
            };
        }
        if let UiEvent::WindowMetrics(metrics) = &event {
            self.window_metrics = *metrics;
        }
        // A fast press and release can land in one event batch. Preparing
        // geometry for Up may have just emitted StartDragging for Down.
        // Consume it while the primary press still has a live origin.
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        let flushed_press = matches!(&event, UiEvent::Pointer(p)
            if p.phase == PointerPhase::Up && p.button == Some(PointerButton::Primary))
            && self.drain_effects();
        if let UiEvent::Pointer(p) = &event {
            self.update_pointer_state(p.position, p.buttons, p.properties);
            #[cfg(any(target_os = "windows", target_os = "linux"))]
            if p.properties.primary
                && matches!(
                    p.phase,
                    PointerPhase::Up | PointerPhase::Cancel | PointerPhase::Leave
                )
            {
                self.finish_titlebar_click(p);
            }
            match p.phase {
                PointerPhase::Move
                    if self.take_window_drag(p.properties.id, p.position)
                        && start_move(p.properties) =>
                {
                    self.hand_off_window_drag(p.position, p.properties);
                    return EventResponse::handled();
                }
                PointerPhase::Cancel | PointerPhase::Leave | PointerPhase::Up => {
                    if self
                        .pending_window_drag
                        .is_some_and(|(id, _)| id == p.properties.id)
                        && (p.phase != PointerPhase::Up
                            || p.buttons & PointerButton::Primary.mask() == 0)
                    {
                        self.pending_window_drag = None;
                    }
                    if p.buttons == 0 {
                        self.pointer_states.remove(&p.properties.id);
                    }
                }
                _ => {}
            }
        }
        if let UiEvent::ModifiersChanged(mods) = &event {
            self.modifiers = *mods;
        }
        let response = self.dispatch_event(event);
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        if flushed_press {
            return EventResponse {
                handled: true,
                request_redraw: true,
                ..response
            };
        }
        response
    }
}
impl Host for App {
    fn configure_text_fallback(&self, text: &mut plico_renderer::TextContext) {
        if let Some(enable) = self.services.text_fallback {
            enable(text);
        }
    }

    fn refresh_millihertz(&self) -> Option<u32> {
        self.native_host.as_ref()?.nominal_refresh
    }
    #[cfg(target_os = "linux")]
    fn primary_paste_enabled(&self) -> bool {
        #[cfg(feature = "linux-dbus")]
        if self
            .native_host
            .as_ref()
            .is_some_and(|s| s.preferences.disable_primary_paste)
        {
            return false;
        }
        self.services.clipboard.is_some()
    }

    #[cfg(all(target_os = "linux", feature = "linux-webview"))]
    fn trackpad_pinch(
        &mut self,
        seat: u32,
        position: Option<plico_renderer::Point>,
        delta: f64,
        phase: plico_renderer::GesturePhase,
    ) -> bool {
        self.embedded_views
            .as_mut()
            .is_some_and(|views| views.trackpad_pinch(seat, position, delta, phase))
    }

    #[cfg(target_os = "windows")]
    fn native_pointer_cursor(&mut self) -> plico_renderer::style::CursorStyle {
        self.embedded_views
            .as_ref()
            .and_then(|v| v.cursor())
            .unwrap_or_else(|| self.source.pointer_cursor())
    }
    fn native_ime_state(&mut self) -> Option<plico_renderer::ImeState> {
        #[cfg(all(target_os = "linux", feature = "linux-webview"))]
        if let Some(snapshot) = self
            .embedded_views
            .as_ref()
            .and_then(|views| views.ime_state())
        {
            return snapshot;
        }
        self.source.ime_state()
    }

    fn source(&mut self) -> &mut dyn FrameSource {
        self.source.as_mut()
    }
    fn set_wake(&mut self, wake: WakeCallback) {
        self.set_wake_callback(wake);
    }
    fn dispatch(&mut self, event: UiEvent) -> EventResponse {
        let mut move_requested = false;
        let response = self.dispatch_native_input(
            event,
            &mut |_| {
                move_requested = true;
                true
            },
            None,
        );
        if move_requested {
            self.pending_window_commands
                .push((self.window_key, WindowCommand::StartDragging));
        }
        response
    }

    fn dispatch_with_window_move(
        &mut self,
        event: UiEvent,
        start: &mut dyn FnMut(PointerProperties) -> bool,
    ) -> EventResponse {
        self.dispatch_native_input(event, start, None)
    }

    fn dispatch_ime(&mut self, event: plico_renderer::ImeEvent, client: u64) -> EventResponse {
        self.dispatch_native_input(UiEvent::Ime(event), &mut |_| false, Some(client))
    }

    #[cfg(any(all(target_os = "linux", feature = "linux-dbus"), target_os = "macos"))]
    fn update_metrics(&mut self, m: &mut WindowMetrics) {
        if self.services.native.preferences.is_none() {
            return;
        }
        let prefs = &mut self.native_host.as_mut().unwrap().preferences;
        prefs.refresh();
        let p = prefs.snapshot();
        #[cfg(target_os = "linux")]
        {
            m.color_scheme = prefs.scheme;
        }
        m.reduced_motion = p.reduce_motion;
        m.high_contrast = p.high_contrast;
        m.reduced_transparency = p.reduce_transparency;
    }
    fn drag_pixels(
        &mut self,
        gpu: &mut plico_wgpu::WgpuWindow,
        req: &NativeDragRequest,
    ) -> Option<plico_window::DragPixels> {
        (self.services.native.preview?)(self, gpu, req)
    }
    fn before_frame(
        &mut self,
        text: &mut plico_renderer::TextContext,
        _gpu: &mut plico_wgpu::WgpuWindow,
    ) {
        let s = self.native_host.as_mut().unwrap();
        #[cfg(feature = "profiling")]
        {
            s.probe = (!self.window_metrics.occluded)
                .then(crate::frame_recorder::begin)
                .flatten();
            if let Some(frame) = &s.probe {
                _gpu.begin_frame_probe(plico_wgpu::FrameProbe {
                    id: frame.id,
                    gpu: crate::frame_recorder::gpu,
                    display: crate::frame_recorder::display,
                });
            }
        }
        #[cfg(target_os = "macos")]
        if self.window_options.corner_radius > 0
            && let Some(surface) = s.dialog_parent.as_ref()
        {
            let radius = if self.window_metrics.maximized || self.window_metrics.fullscreen {
                0
            } else {
                self.window_options.corner_radius
            };
            s.frame.apply(
                surface,
                radius,
                self.window_options.has_shadow,
                [
                    self.window_metrics.physical_width,
                    self.window_metrics.physical_height,
                ],
            );
        }
        let (active, actions) = s
            .access
            .as_mut()
            .map(|access| access.prepare())
            .unwrap_or_default();
        self.source
            .set_semantics_enabled(self.force_semantics || active);
        for action in actions {
            if s.modal_filter.is_some() {
                continue;
            }
            if let Err(e) = self.source.prepare_for_event(text) {
                tracing::warn!(%e,"accessibility preparation failed");
                break;
            }
            embedded_views::dispatch_semantic_action(
                self.source.as_mut(),
                self.embedded_views.as_mut(),
                action,
            );
        }
    }
    fn finish_scene(
        &mut self,
        scene: &mut plico_renderer::Scene,
        metrics: WindowMetrics,
        text: &mut plico_renderer::TextContext,
        gpu: &mut plico_wgpu::WgpuWindow,
    ) -> peniko::Color {
        self.frame_stats.text = text.take_text_stats();
        if let Some(access) = &mut self.native_host.as_mut().unwrap().access {
            access.publish(self.source.as_mut(), metrics, true);
        }
        if let Some(hud) = &self.inline_hud {
            hud.paint(
                scene,
                text,
                self.frame_stats,
                [metrics.logical_width, metrics.logical_height],
                metrics.scale_factor,
            );
        }
        let base = self.source.base_color();
        #[cfg(target_os = "linux")]
        let base =
            crate::window_frame::clip_linux_client(scene, &self.window_options, &metrics, base);
        if let Some(mut request) = self.source.take_screenshot_request() {
            let size = [metrics.physical_width, metrics.physical_height];
            let result = gpu
                .capture_rgba(scene, size, base)
                .map_err(|e| e.to_string())
                .and_then(|pixels| {
                    let image = desktop::rgba(size, pixels)?;
                    crate::renderer::write_png_file(&image, &mut request.file, &request.path)
                        .map_err(|e| e.to_string())?;
                    Ok(request.path.clone())
                });
            drop(request.file);
            self.source.complete_screenshot(&request.path, result);
            if metrics.occluded {
                gpu.trim_gpu_cache();
            }
        }
        base
    }
    fn frame_presented(&mut self, gpu: &mut plico_wgpu::WgpuWindow, f: plico_window::FrameSample) {
        let now = Instant::now();
        let native = self.native_host.as_ref().unwrap();
        #[cfg(all(target_os = "linux", feature = "wayland"))]
        let feedback = gpu
            .uses_wayland_clock()
            .then(|| gpu.wayland_presentation())
            .flatten()
            .filter(|(time, interval)| *time >= native.refresh_changed_at && !interval.is_zero());
        #[cfg(not(all(target_os = "linux", feature = "wayland")))]
        let feedback: Option<(Instant, std::time::Duration)> = None;
        self.frame_stats.display_refresh_hz = feedback
            .map(|(_, interval)| 1. / interval.as_secs_f64())
            .or_else(|| native.nominal_refresh.map(|rate| f64::from(rate) / 1000.));
        if let Some((_, interval)) = feedback {
            self.source.set_presentation_lead(interval / 2);
        }
        if let Some(views) = &mut self.embedded_views
            && views.finish_frame(
                f.accepted,
                self.source.composited_embedded_views(),
                [0.; 2],
                self.window_metrics.scale_factor,
            )
        {
            if views.occludes_parent_drawable() {
                gpu.invalidate_presentation();
            }
            if views.sync_tab_stops(self.source.as_mut())
                && let Some(access) = &mut self.native_host.as_mut().unwrap().access
            {
                access.publish(self.source.as_mut(), self.window_metrics, false);
            }
        }
        let presented = f.accepted && !gpu.last_present_skipped();
        #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
        if presented && let Some(idle) = self.native_host.as_mut().and_then(|s| s.idle.as_mut()) {
            idle.presented();
        }
        let budget = presented.then(|| gpu.frame_budget());
        #[cfg(feature = "profiling")]
        if let Some(probe) = self.native_host.as_mut().unwrap().probe.take() {
            let surface = gpu.end_frame_probe();
            probe.finish(
                self.window_key.into_packed(),
                now,
                surface.resized,
                presented,
                f.nodes,
                [f.build_ms, f.scene_ms, f.present_ms],
                budget,
                surface,
            );
        }
        self.frame_stats
            .update(f.build_ms, f.scene_ms, f.present_ms, f.nodes);
        self.frame_stats.viewport_w = self.window_metrics.logical_width;
        self.frame_stats.viewport_h = self.window_metrics.logical_height;
        self.frame_stats.damage_coverage = f.accepted.then(|| gpu.last_damage_coverage());
        if let Some(b) = budget {
            self.frame_stats.apply_budget(b);
        }
        self.source.augment_frame_stats(&mut self.frame_stats);
        self.source.push_frame_stats(&self.frame_stats);
        if let Some(hud) = &mut self.inline_hud
            && presented
        {
            hud.begin_frame(now);
        }
        if let Some(m) = &self.hud_metrics {
            m.borrow_mut().observe(now, self.frame_stats, presented);
        }
        #[cfg(feature = "recording")]
        if f.accepted {
            let s = self.native_host.as_mut().unwrap();
            s.sequence += 1;
            self.recording.sample(
                gpu,
                [
                    self.window_metrics.physical_width,
                    self.window_metrics.physical_height,
                ],
                !presented,
                s.sequence,
                [f.build_ms, f.scene_ms, f.present_ms],
            );
        }
    }
    fn exiting(&self) -> bool {
        self.application_exit_requested || self.application_relaunch_requested
    }
    fn poll(&mut self, _: &mut Vec<WindowCommand>) -> bool {
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        let changed =
            self.poll_background_work() | self.native_host.as_ref().unwrap().redraw.replace(false);
        self.drain_embedded_view_tab_exits();
        #[cfg(target_os = "linux")]
        let changed = self
            .services
            .clipboard
            .is_some_and(|clipboard| (clipboard.poll)(self))
            | self.poll_background_work();
        #[cfg(all(target_os = "linux", feature = "linux-dbus"))]
        if let Some(sync) = self.services.native.idle
            && let Some(idle) = self.native_host.as_mut().and_then(|s| s.idle.as_mut())
        {
            sync(
                idle,
                !self.window_metrics.occluded && self.source.inhibit_display_idle(),
            );
        }
        #[cfg(all(target_os = "linux", feature = "linux-webview"))]
        if let Some(v) = self.embedded_views.as_mut() {
            return changed | v.poll_frames(self.source.as_mut());
        }
        changed
    }
}

impl App {
    fn drag_preview(
        &mut self,
        gpu: &mut plico_wgpu::WgpuWindow,
        req: &NativeDragRequest,
    ) -> Option<plico_window::DragPixels> {
        use native_drag::preview;
        let icon = req
            .image
            .as_ref()
            .and_then(|i| preview::image_pixels(i.image.data(), i.hotspot, 1.))
            .or_else(|| {
                let crop = req.preview?;
                let (size, pixels) = gpu.read_retained_rgba().ok()??;
                let image = desktop::rgba(size, pixels).ok()?;
                preview::drag_pixels(&image, crop, self.window_metrics.scale_factor, [0., 0.])
            })?;
        Some(plico_window::DragPixels {
            size: [icon.image.width(), icon.image.height()],
            offset: icon.offset,
            bytes: icon.image.into_raw(),
        })
    }
}
