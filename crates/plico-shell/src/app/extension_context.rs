use super::*;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use peniko::Color;

impl ExtensionContext<'_> {
    #[cfg(target_os = "macos")]
    pub(super) fn webview_redraw(&self, key: WindowResourceKey) -> Option<Rc<dyn Fn()>> {
        #[cfg(not(feature = "wgpu"))]
        match *self.host {}
        #[cfg(feature = "wgpu")]
        {
            let redraw = self.visible_app(key)?.native_host.as_ref()?.redraw.clone();
            let wake = self.host.driver.window_wake(key);
            Some(Rc::new(move || {
                redraw.set(true);
                wake();
            }))
        }
    }
    #[cfg(all(target_os = "linux", feature = "wgpu", feature = "global-hotkeys"))]
    pub(crate) fn wayland_dialog_parent(&self) -> Option<plico_window::DialogParent> {
        let d = &self.host;
        d.apps
            .values()
            .filter_map(|app| {
                let parent = d.driver.dialog_parent(app.window_key)?;
                if parent.xid().is_some() {
                    return None;
                }
                Some((
                    (!app.window_metrics.focused, app.window_key.into_packed()),
                    parent,
                ))
            })
            .min_by_key(|(order, _)| *order)
            .map(|(_, parent)| parent)
    }

    fn visible_app(&self, window_key: WindowResourceKey) -> Option<&App> {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            self.host.apps.get(&window_key)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            self.host
                .windows
                .values()
                .find(|app| app.window_key == window_key)
        }
    }
    fn visible_mut(&mut self, key: WindowResourceKey) -> Option<&mut App> {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            self.host.apps.get_mut(&key)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            find_window_by_key(self.host.windows.values_mut(), key)
        }
    }
    fn primary(&mut self) -> Option<&mut App> {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            self.host.primary()
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            self.host.windows.values_mut().next()
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    fn active_loop(&self) -> Option<&dyn ActiveEventLoop> {
        Some(self.host.event_loop)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn visible_shell(&self, window_key: WindowResourceKey) -> Option<&Shell> {
        self.visible_app(window_key)?.state.as_ref()
    }

    /// Serialize the primary window's persisted state, when its source has any.
    pub fn persisted_snapshot(&mut self) -> Option<Vec<u8>> {
        self.primary()
            .and_then(|app| app.source.persisted_snapshot())
    }
    /// Replace the primary window's persisted state before the first frame.
    pub fn restore_persisted(&mut self, bytes: &[u8]) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            d.driver
                .request_redraw(crate::initial_window_resource_key(0));
        }
        self.primary().is_some_and(|app| {
            app.source.restore_persisted(bytes);
            true
        })
    }
    /// Render the latest completed native scene for a visible window.
    pub fn render_screenshot(
        &mut self,
        window_key: WindowResourceKey,
        path: &std::path::Path,
    ) -> Result<(), String> {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            d.screenshot(window_key, path)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let app = self
                .visible_mut(window_key)
                .ok_or_else(|| "native window is not visible".to_owned())?;
            let shell = app
                .state
                .as_mut()
                .ok_or_else(|| "native window has no render surface".to_owned())?;
            let base_color = if shell.client_frame_inset() > 0. {
                Color::TRANSPARENT
            } else {
                app.source.base_color()
            };
            let (width, height) = shell.size();
            shell
                .renderer
                .capture(&shell.scene, width, height, base_color)
                .and_then(|image| crate::renderer::save_png(&image, &path.to_string_lossy()))
                .map_err(|error| error.to_string())
        }
    }

    /// Attach a native underlay or composited view host. Underlays require an
    /// alpha-capable surface. A composited host can outlive a hidden window.
    pub fn attach_embedded_view_host(
        &mut self,
        window_key: WindowResourceKey,
        host: Box<dyn EmbeddedViewHost>,
    ) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            let Some(app) = d.apps.get_mut(&window_key) else {
                return false;
            };
            if app.embedded_views.is_some()
                || (!host.composited() && !d.driver.supports_transparency(window_key))
            {
                return false;
            }
            app.embedded_views = Some(embedded_views::EmbeddedViews::new(host));
            d.driver.request_redraw(window_key);
            true
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let Some(app) = self.visible_mut(window_key) else {
                return false;
            };
            let Some(shell) = app.state.as_ref() else {
                return false;
            };
            if app.embedded_views.is_some() || !shell.renderer.supports_transparency() {
                return false;
            }
            app.embedded_views = Some(embedded_views::EmbeddedViews::new(host));
            shell.window().request_redraw();
            true
        }
    }

    /// Return the latest logical and physical metrics for a visible window.
    pub fn window_metrics(&self, window_key: WindowResourceKey) -> Option<WindowMetrics> {
        self.visible_app(window_key).map(|app| app.window_metrics)
    }

    /// Physical pixel dimensions of the display hosting this window.
    ///
    /// Includes taskbars and other reserved space. A backend that cannot
    /// identify the current display or its active mode returns `None`.
    pub fn window_monitor_size(&self, window_key: WindowResourceKey) -> Option<[u32; 2]> {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &*self.host;
            d.driver.monitor_size(window_key)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let monitor = self.visible_shell(window_key)?.window().current_monitor()?;
            let size = monitor.current_video_mode()?.size();
            (size.width > 0 && size.height > 0).then_some([size.width, size.height])
        }
    }

    /// Nominal refresh rate in Hz of the display hosting the window.
    pub fn window_monitor_refresh_rate(&self, window_key: WindowResourceKey) -> Option<f64> {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &*self.host;
            d.driver
                .monitor_refresh_millihertz(window_key)
                .map(|rate| f64::from(rate) / 1000.)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let monitor = self.visible_shell(window_key)?.window().current_monitor()?;
            let refresh = monitor.current_video_mode()?.refresh_rate_millihertz()?;
            Some(f64::from(refresh.get()) / 1000.)
        }
    }

    /// Request a new logical inner size for a visible native window.
    ///
    /// The platform applies the window's size constraints. A successful request
    /// may take effect on a later frame.
    pub fn resize_window(
        &mut self,
        window_key: WindowResourceKey,
        width: u32,
        height: u32,
    ) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            d.driver.resize(window_key, width, height)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            if width == 0 || height == 0 {
                return false;
            }
            let Some(app) = self.visible_mut(window_key) else {
                return false;
            };
            let Some(shell) = app.state.as_mut() else {
                return false;
            };
            let inset = shell.client_frame_inset();
            if let Some(size) = shell.window().request_surface_size(
                LogicalSize::new(
                    f64::from(width) + inset * 2.,
                    f64::from(height) + inset * 2.,
                )
                .into(),
            ) {
                // Some platforms apply the size synchronously and need not emit a
                // SurfaceResized event. Never keep rendering at the old extent.
                shell.resize(size.width, size.height);
                app.sync_window_metrics();
            }
            true
        }
    }

    /// Begin an OS-managed move from the current pointer-down gesture.
    /// A macOS titlebar double click can consume it as the system's action.
    /// On Linux, a successful request may wait for the drag threshold.
    pub fn start_window_drag(&mut self, window_key: WindowResourceKey) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            d.arm_window_drag(window_key)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            self.visible_mut(window_key)
                .and_then(|app| app.state.as_mut())
                .is_some_and(|shell| shell.start_window_drag())
        }
    }

    /// Request a physical desktop position, clamped to an available monitor.
    /// Compositors that do not expose absolute positions return false.
    pub fn position_window(&mut self, window_key: WindowResourceKey, x: i32, y: i32) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            d.driver.position(window_key, [x, y])
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let Some(shell) = self.visible_shell(window_key) else {
                return false;
            };
            if shell.window().outer_position().is_err() {
                return false;
            }
            let Some(active) = self.active_loop() else {
                return false;
            };
            let monitors: Vec<_> = active
                .available_monitors()
                .filter_map(|monitor| {
                    Some((monitor.position()?, monitor.current_video_mode()?.size()))
                })
                .collect();
            let monitor = monitors
                .iter()
                .find(|(origin, size)| {
                    i64::from(x) >= i64::from(origin.x)
                        && i64::from(y) >= i64::from(origin.y)
                        && i64::from(x) < i64::from(origin.x) + i64::from(size.width)
                        && i64::from(y) < i64::from(origin.y) + i64::from(size.height)
                })
                .or_else(|| monitors.first());
            let (x, y) = monitor.map_or((x, y), |(origin, size)| {
                let (width, height) = shell.size();
                let right = (i64::from(origin.x) + i64::from(size.width.saturating_sub(width)))
                    .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                    as i32;
                let bottom = (i64::from(origin.y) + i64::from(size.height.saturating_sub(height)))
                    .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                    as i32;
                (
                    x.clamp(origin.x, right.max(origin.x)),
                    y.clamp(origin.y, bottom.max(origin.y)),
                )
            });
            shell
                .window()
                .set_outer_position(winit::dpi::PhysicalPosition::new(x, y).into());
            true
        }
    }

    /// Place a utility window near the upper-right of its current monitor.
    pub fn place_window_top_right(&mut self, window_key: WindowResourceKey, margin: u32) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            d.driver.place_top_right(window_key, margin)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let Some(shell) = self.visible_shell(window_key) else {
                return false;
            };
            let Some(monitor) = shell
                .window()
                .current_monitor()
                .or_else(|| self.active_loop()?.primary_monitor())
            else {
                return false;
            };
            let (Some(origin), Some(mode)) = (monitor.position(), monitor.current_video_mode())
            else {
                return false;
            };
            let margin = (f64::from(margin) * monitor.scale_factor()).round() as u32;
            let size = mode.size();
            let (width, _) = shell.size();
            let x = (i64::from(origin.x)
                + i64::from(size.width.saturating_sub(width).saturating_sub(margin)))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            let y = origin.y.saturating_add(margin.min(i32::MAX as u32) as i32);
            self.position_window(window_key, x, y)
        }
    }

    /// Return the latest immutable semantic snapshot for a visible window.
    ///
    /// Extensions should treat values as potentially sensitive and avoid
    /// persisting them unless their API explicitly opts into doing so.
    pub fn semantic_snapshot(
        &mut self,
        window_key: WindowResourceKey,
    ) -> Option<Arc<crate::SemanticSnapshot>> {
        self.visible_mut(window_key)?.source.semantic_snapshot()
    }

    /// Return the unique matching semantic node from the latest retained snapshot.
    ///
    /// Callers that dispatch interaction must reject disabled nodes. Snapshot
    /// queries intentionally retain them so test assertions can inspect the
    /// disabled state. Ambiguous matches return `None` rather than implicitly
    /// selecting whichever node happens to appear first.
    pub fn semantic_node_by_role(
        &mut self,
        window_key: WindowResourceKey,
        role: &str,
        label: &str,
    ) -> Option<crate::SemanticNode> {
        let snapshot = self.semantic_snapshot(window_key)?;
        let role = SemanticRole::from_name(role)?;
        snapshot.node_by_role(role, label, None).cloned()
    }

    /// Return one explicit zero-based occurrence in semantic source order.
    pub fn semantic_node_by_role_at(
        &mut self,
        window_key: WindowResourceKey,
        role: &str,
        label: &str,
        index: usize,
    ) -> Option<crate::SemanticNode> {
        let snapshot = self.semantic_snapshot(window_key)?;
        let role = SemanticRole::from_name(role)?;
        snapshot.node_by_role(role, label, Some(index)).cloned()
    }

    /// Return whether the latest semantic snapshot focuses `node_id`.
    pub fn semantic_node_focused(&mut self, window_key: WindowResourceKey, node_id: u64) -> bool {
        self.visible_mut(window_key)
            .and_then(|app| app.source.semantic_snapshot())
            .is_some_and(|snapshot| snapshot.focus == Some(node_id))
    }

    /// Deliver synthetic input through the same frame-source path as winit.
    pub fn dispatch_event(&mut self, window_key: WindowResourceKey, event: UiEvent) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            let Some(app) = d.apps.get_mut(&window_key) else {
                return false;
            };
            if let Some(text) = d.driver.text(window_key)
                && app.source.prepare_for_input(text, &event).is_err()
            {
                return false;
            }
            if plico_window::Host::dispatch(app, event).request_redraw {
                d.driver.request_redraw(window_key);
            }
            true
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let Some(app) = self.visible_mut(window_key) else {
                return false;
            };
            app.dispatch_event(event);
            true
        }
    }

    /// Route semantic focus to a node in a visible logical window.
    pub fn focus_semantic_node(&mut self, window_key: WindowResourceKey, node_id: u64) -> bool {
        self.dispatch_semantic_action(window_key, SemanticAction::Focus { target: node_id })
    }

    /// Dispatch an explicit semantic action to a visible logical window.
    ///
    /// Native automation adapters use this to share the same focus and
    /// scroll-into-view behavior as platform accessibility clients.
    pub fn dispatch_semantic_action(
        &mut self,
        window_key: WindowResourceKey,
        action: SemanticAction,
    ) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &mut *self.host;
            let Some(app) = d.apps.get_mut(&window_key) else {
                return false;
            };
            if let Some(text) = d.driver.text(window_key)
                && app.source.prepare_for_event(text).is_err()
            {
                return false;
            }
            d.driver.request_redraw(window_key);
        }
        let Some(app) = self.visible_mut(window_key) else {
            return false;
        };
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        if let Some(shell) = app.state.as_mut()
            && let Err(source) = app.source.prepare_for_event(&mut shell.tcx)
        {
            crate::telemetry::report_error(
                "semantic action preparation rejected",
                &crate::Error::Frame { source },
            );
            return false;
        }
        embedded_views::dispatch_semantic_action(
            app.source.as_mut(),
            app.embedded_views.as_mut(),
            action,
        )
    }

    /// Find one uniquely matching enabled semantic node and activate it through
    /// the normal pointer hit-test and event-dispatch path.
    pub fn click_by_role(
        &mut self,
        window_key: WindowResourceKey,
        role: &str,
        label: &str,
    ) -> bool {
        self.click_by_role_occurrence(window_key, role, label, None)
    }

    /// Activate one explicit zero-based occurrence in semantic source order.
    pub fn click_by_role_at(
        &mut self,
        window_key: WindowResourceKey,
        role: &str,
        label: &str,
        index: usize,
    ) -> bool {
        self.click_by_role_occurrence(window_key, role, label, Some(index))
    }

    fn click_by_role_occurrence(
        &mut self,
        window_key: WindowResourceKey,
        role: &str,
        label: &str,
        index: Option<usize>,
    ) -> bool {
        let Some(app) = self.visible_mut(window_key) else {
            return false;
        };
        let Some(snapshot) = app.source.semantic_snapshot() else {
            return false;
        };
        let Some(node) = SemanticRole::from_name(role)
            .and_then(|role| snapshot.node_by_role(role, label, index))
        else {
            return false;
        };
        if node.disabled {
            return false;
        }
        let position = Point {
            x: f64::from((node.bounds[0] + node.bounds[2]) * 0.5),
            y: f64::from((node.bounds[1] + node.bounds[3]) * 0.5),
        };
        let click = |phase, buttons| {
            UiEvent::Pointer(PointerEvent {
                phase,
                position,
                button: Some(PointerButton::Primary),
                buttons,
                modifiers: Modifiers::default(),
                properties: PointerProperties::default(),
            })
        };
        self.dispatch_event(window_key, click(PointerPhase::Down, 1))
            && self.dispatch_event(window_key, click(PointerPhase::Up, 0))
    }

    /// Route an asynchronous effect completion to a visible window's source.
    pub fn complete_effect(
        &mut self,
        window_key: WindowResourceKey,
        completion: crate::EffectCompletion,
    ) -> bool {
        let Some(app) = self.visible_mut(window_key) else {
            return false;
        };
        app.source.complete_effect(completion);
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        self.host.driver.request_redraw(window_key);
        true
    }

    /// Return a visible window's raw handle for a platform extension.
    pub fn window_handle(&self, window_key: WindowResourceKey) -> Option<RawWindowHandle> {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let d = &*self.host;
            d.driver.raw_handle(window_key)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            self.visible_shell(window_key)?.raw_window_handle().ok()
        }
    }

    /// Return a visible window's physical-pixels-per-logical-pixel scale.
    pub fn window_scale_factor(&self, window_key: WindowResourceKey) -> Option<f64> {
        #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
        {
            self.visible_app(window_key)
                .map(|a| a.window_metrics.scale_factor)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            self.visible_app(window_key).map(|a| {
                a.state
                    .as_ref()
                    .map_or(a.window_metrics.scale_factor, Shell::scale_factor)
            })
        }
    }

    /// Return lifecycle state for a visible or surface-released window.
    pub fn window_lifecycle(&self, window_key: WindowResourceKey) -> Option<WindowLifecycle> {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(any(
            not(any(target_os = "linux", target_os = "windows", target_os = "macos")),
            feature = "wgpu"
        ))]
        {
            self.visible_app(window_key)
                .or_else(|| {
                    #[cfg(all(
                        any(target_os = "linux", target_os = "windows", target_os = "macos"),
                        feature = "wgpu"
                    ))]
                    {
                        self.host.hidden.get(&window_key)
                    }
                    #[cfg(not(any(
                        target_os = "linux",
                        target_os = "windows",
                        target_os = "macos"
                    )))]
                    {
                        let ContextHost { hidden_windows, .. } = &self.host;
                        hidden_windows.get(&window_key)
                    }
                })
                .map(|app| app.lifecycle)
        }
    }

    /// Show a hidden window or recreate a previously released surface.
    pub fn show_window(&mut self, window_key: WindowResourceKey) -> bool {
        self.show_window_with_token(window_key, None)
    }

    /// Show a window using the activation token from a desktop event such as
    /// a portal shortcut. The Wayland compositor makes the final focus decision.
    pub fn show_window_with_token(
        &mut self,
        window_key: WindowResourceKey,
        token: Option<&str>,
    ) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            self.host.show(window_key, token)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let _ = token;
            let ContextHost {
                windows,
                hidden_windows,
                event_loop,
            } = &mut self.host;
            let event_loop = *event_loop;

            if let Some(app) = find_window_by_key(windows.values_mut(), window_key) {
                let Some(shell) = app.state.as_mut() else {
                    return false;
                };
                let capabilities = window_capabilities(shell.raw_window_handle().ok());
                match app.lifecycle.transition(WindowIntent::Show, capabilities) {
                    Some(WindowEffect::SetVisible(true)) => {
                        app.skipped_present_deadline = None;
                        shell.invalidate_presentation();
                        shell.window().set_visible(true);
                    }
                    None => {}
                    _ => return false,
                }
                shell.window().set_minimized(false);
                shell.window().focus_window();
                shell.window().request_redraw();
                return true;
            }

            let Some(mut app) = hidden_windows.remove(&window_key) else {
                return false;
            };
            let mut lifecycle = app.lifecycle;
            if lifecycle.transition(WindowIntent::Show, WindowCapabilities::default())
                != Some(WindowEffect::RecreateSurface)
            {
                hidden_windows.insert(window_key, app);
                return false;
            }
            let Some(window_id) = app.ensure_surface(event_loop) else {
                hidden_windows.insert(window_key, app);
                return false;
            };
            app.lifecycle = lifecycle;
            windows.insert(window_id, app);
            true
        }
    }

    /// Hide a logical window using capabilities derived from its native handle.
    pub fn hide_window(&mut self, window_key: WindowResourceKey) -> bool {
        self.hide_window_with_capabilities(window_key, None)
    }

    /// Hide using an optional capability override. The override exists for the
    /// deterministic test host; production derives capabilities from the real
    /// native handle.
    pub fn hide_window_with_capabilities(
        &mut self,
        window_key: WindowResourceKey,
        override_capabilities: Option<WindowCapabilities>,
    ) -> bool {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            let _ = override_capabilities;
            self.host.hide(window_key)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let ContextHost {
                windows,
                hidden_windows,
                event_loop,
            } = &mut self.host;
            let event_loop = *event_loop;

            let Some(app) = find_window_by_key(windows.values_mut(), window_key) else {
                return false;
            };
            let Some(shell) = app.state.as_mut() else {
                return false;
            };
            let Ok(handle) = shell.raw_window_handle() else {
                return false;
            };
            let capabilities =
                override_capabilities.unwrap_or_else(|| window_capabilities(Some(handle)));
            match app.lifecycle.transition(WindowIntent::Hide, capabilities) {
                Some(WindowEffect::ReleaseSurface) => {
                    let window_id = shell.window().id();
                    let Some(mut app) = windows.remove(&window_id) else {
                        return false;
                    };
                    app.destroy_surfaces(event_loop);
                    hidden_windows.insert(window_key, app);
                    true
                }
                Some(WindowEffect::SetVisible(false)) => {
                    if let Some(views) = &mut app.embedded_views {
                        views.hide();
                        if views.sync_tab_stops(app.source.as_mut()) {
                            shell.publish_semantics(app.source.semantic_snapshot());
                        }
                    }
                    shell.prepare_hide();
                    shell.window().set_visible(false);
                    true
                }
                None => true,
                _ => false,
            }
        }
    }

    /// Request orderly termination of the shared native event loop.
    pub fn exit(&self) {
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        match *self.host {}
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            self.host.exit.set(true)
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            self.host.event_loop.exit()
        }
    }
}
