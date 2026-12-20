use super::*;

impl App {
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn logical_pointer_position(&self, position: PhysicalPosition<f64>) -> Point {
        let scale = self
            .state
            .as_ref()
            .map_or(1.0, |shell| shell.scale_factor());
        event_translate::content_pointer_position(position, scale)
    }

    pub(super) fn update_pointer_state(
        &mut self,
        position: Point,
        buttons: u32,
        properties: PointerProperties,
    ) {
        self.pointer_states
            .insert(properties.id, (position, buttons, properties));
        if properties.primary {
            self.pointer_position = position;
            self.pointer_buttons = buttons;
        }
    }

    // Only a press armed by StartDragging that never crossed the drag
    // threshold can be a title-bar click. Other releases break the sequence.
    #[cfg(all(any(target_os = "windows", target_os = "linux"), feature = "wgpu"))]
    pub(super) fn finish_titlebar_click(&mut self, event: &PointerEvent) {
        #[cfg(target_os = "windows")]
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::GetDoubleClickTime,
            WindowsAndMessaging::{GetSystemMetrics, SM_CXDOUBLECLK, SM_CYDOUBLECLK},
        };
        let previous = self.last_titlebar_click.take();
        let Some((id, origin)) = self.pending_window_drag else {
            return;
        };
        if event.phase != PointerPhase::Up
            || event.button != Some(PointerButton::Primary)
            || event.properties.pointer_type != plico_renderer::platform::event::PointerType::Mouse
            || id != event.properties.id
            || !self.window_options.resizable
            || self.window_metrics.fullscreen
        {
            return;
        }
        let now = Instant::now();
        if let Some((at, point)) = previous {
            #[cfg(target_os = "linux")]
            let matches = now.duration_since(at).as_millis() <= 400
                && (point.x - origin.x).abs() <= 5.
                && (point.y - origin.y).abs() <= 5.;
            #[cfg(target_os = "windows")]
            let scale = self.window_metrics.scale_factor.max(1.);
            #[cfg(target_os = "windows")]
            // SAFETY: Win32 reads the current user's double-click preferences.
            let matches = unsafe {
                now.duration_since(at).as_millis() <= u128::from(GetDoubleClickTime())
                    && (point.x - origin.x).abs() * scale * 2.
                        <= f64::from(GetSystemMetrics(SM_CXDOUBLECLK))
                    && (point.y - origin.y).abs() * scale * 2.
                        <= f64::from(GetSystemMetrics(SM_CYDOUBLECLK))
            };
            if matches {
                self.pending_window_commands
                    .push((self.window_key, WindowCommand::ToggleMaximized));
                return;
            }
        }
        self.last_titlebar_click = Some((now, origin));
    }

    // A pressed response can be observed by multiple rebuilds. Only arm once
    // per gesture, preserving the origin across those repeated commands.
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    pub(super) fn arm_window_drag(&mut self) -> bool {
        #[cfg(all(target_os = "macos", feature = "wgpu"))]
        if let Some(service) = &self.native_host
            && let Some(surface) = &service.dialog_parent
            && let Some(action) = service.input.prepare_titlebar_double_click(surface)
        {
            self.pending_window_drag = None;
            action.perform();
            return true;
        }
        if self.pending_window_drag.is_none() {
            self.pending_window_drag =
                self.pointer_states
                    .values()
                    .find_map(|&(pos, buttons, props)| {
                        (props.primary && buttons & PointerButton::Primary.mask() != 0)
                            .then_some((props.id, pos))
                    });
        }
        self.pending_window_drag.is_some()
    }

    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    pub(super) fn take_window_drag(&mut self, id: PointerId, position: Point) -> bool {
        let Some((owner, origin)) = self.pending_window_drag else {
            return false;
        };
        if id != owner {
            return false;
        }
        if !self
            .pointer_states
            .get(&id)
            .is_some_and(|&(_, buttons, _)| buttons & PointerButton::Primary.mask() != 0)
        {
            self.pending_window_drag = None;
            return false;
        }
        // Match GTK/MyGO's drag threshold so a title click can still focus a pane.
        if (position.x - origin.x).hypot(position.y - origin.y) < 8. {
            return false;
        }
        self.pending_window_drag = None;
        true
    }

    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    pub(super) fn hand_off_window_drag(&mut self, position: Point, properties: PointerProperties) {
        // Wayland delivers the release to the compositor, not the pressed
        // widget. Retire the press before dispatch so a rebuild cannot reuse it.
        self.pointer_states.remove(&properties.id);
        self.pointer_buttons = 0;
        self.dispatch_event(UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Cancel,
            position,
            button: None,
            buttons: 0,
            modifiers: self.modifiers,
            properties,
        }));
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn handle_pointer_motion(
        &mut self,
        phase: PointerPhase,
        position: PhysicalPosition<f64>,
        properties: PointerProperties,
    ) -> Option<NativeDragRequest> {
        let position = self.logical_pointer_position(position);
        let buttons = self
            .pointer_states
            .get(&properties.id)
            .map_or(0, |state| state.1);
        self.update_pointer_state(position, buttons, properties);
        let response = self.dispatch_event(UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: None,
            buttons,
            modifiers: self.modifiers,
            properties,
        }));
        self.sync_pointer_cursor();
        response.start_native_drag
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn handle_pointer_left(
        &mut self,
        position: Option<PhysicalPosition<f64>>,
        properties: PointerProperties,
    ) {
        let old = self.pointer_states.get(&properties.id).copied();
        let position = position
            .map(|position| self.logical_pointer_position(position))
            .or_else(|| old.map(|state| state.0))
            .unwrap_or(self.pointer_position);
        let buttons = old.map_or(0, |state| state.1);
        self.update_pointer_state(position, buttons, properties);
        self.dispatch_event(UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Leave,
            position,
            button: None,
            buttons,
            modifiers: self.modifiers,
            properties,
        }));
        self.pointer_states.remove(&properties.id);
        self.sync_pointer_cursor();
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn handle_pointer_button(
        &mut self,
        position: PhysicalPosition<f64>,
        source: ButtonSource,
        state: ElementState,
        properties: PointerProperties,
    ) {
        if let Some(key) = pointer_navigation_key(&source) {
            self.dispatch_event(UiEvent::Key(KeyEvent::logical(
                if state == ElementState::Pressed {
                    KeyPhase::Down
                } else {
                    KeyPhase::Up
                },
                key,
                self.modifiers,
            )));
            return;
        }
        if state == ElementState::Pressed {
            self.sync_multi_click_settings();
        }
        let button = pointer_button(&source);
        let position = self.logical_pointer_position(position);
        let mut buttons = self
            .pointer_states
            .get(&properties.id)
            .map_or(0, |state| state.1);
        self.update_pointer_state(position, buttons, properties);
        if state == ElementState::Pressed
            && properties.primary
            && button == PointerButton::Primary
            && let Some(direction) = self.custom_resize_direction()
            && let Some(shell) = self.state.as_ref()
        {
            match shell.window().drag_resize_window(direction) {
                Ok(()) => {
                    // The compositor owns the gesture until release. Do not
                    // also dispatch it into the UI tree or leave a pressed
                    // button bit set.
                    self.pointer_buttons = 0;
                    self.pointer_states.remove(&properties.id);
                    return;
                }
                Err(error) => {
                    tracing::warn!(
                        ?direction,
                        ?error,
                        "native window manager rejected custom window resize"
                    );
                }
            }
        }
        let phase = match state {
            ElementState::Pressed => {
                buttons |= button_mask(button);
                PointerPhase::Down
            }
            ElementState::Released => {
                buttons &= !button_mask(button);
                PointerPhase::Up
            }
        };
        self.update_pointer_state(position, buttons, properties);
        self.dispatch_event(UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: Some(button),
            buttons,
            modifiers: self.modifiers,
            properties,
        }));
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn handle_wheel(&mut self, delta: MouseScrollDelta, phase: TouchPhase) {
        let (delta_x, delta_y, delta_mode) = match delta {
            // Winit reports the direction content should move; the DOM/Wabou
            // event reports the scroll-position delta.
            MouseScrollDelta::LineDelta(x, y) => (
                -f64::from(x) * crate::WHEEL_LINE_DELTA,
                -f64::from(y) * crate::WHEEL_LINE_DELTA,
                WheelDeltaMode::Line,
            ),
            MouseScrollDelta::PixelDelta(position) => {
                let scale = self
                    .state
                    .as_ref()
                    .map_or(1.0, |shell| shell.scale_factor());
                (
                    -position.x / scale,
                    -position.y / scale,
                    WheelDeltaMode::Pixel,
                )
            }
            // Non-exhaustive upstream: unknown scroll units degrade to pixels.
            _ => (0., 0., WheelDeltaMode::Pixel),
        };
        // Winit's wheel event has no position, so expose the latest logical
        // pointer position as a stable framework invariant.
        self.dispatch_event(UiEvent::Wheel(WheelEvent {
            position: self.pointer_position,
            delta_x,
            delta_y,
            delta_mode,
            phase: gesture_phase(phase),
            modifiers: self.modifiers,
        }));
    }

    /// Drain work which does not require a native surface. This remains active
    /// for close-to-tray windows whose frame source is intentionally retained.
    pub(super) fn poll_background_work(&mut self) -> bool {
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        let (surface_ready, device_lost) = {
            let surface_ready = self
                .state
                .as_ref()
                .is_some_and(|shell| shell.renderer.take_surface_ready());
            let device_lost = self
                .state
                .as_ref()
                .is_some_and(|shell| shell.renderer.device_lost())
                && !self.gpu_recovery.waiting();
            (surface_ready, device_lost)
        };
        #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
        let (surface_ready, device_lost) = (false, false);
        let underlays_changed = self
            .embedded_views
            .as_mut()
            .is_some_and(|views| views.sync_registration(self.source.as_mut()));

        surface_ready
            | underlays_changed
            | self.poll_modal_effects()
            | self.poll_effect_completions()
            | (!device_lost && self.source.poll_async())
            | self.drain_effects()
    }
}
