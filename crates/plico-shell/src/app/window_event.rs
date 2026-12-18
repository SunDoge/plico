use super::*;

impl App {
    pub(super) fn handle_window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) -> bool {
        if matches!(event, WindowEvent::KeyboardInput { .. }) {
            self.drain_embedded_view_tab_exits();
        }
        let mut geometry_changed = false;
        if let Some(shell) = self.state.as_mut() {
            shell
                .accessibility
                .process_window_event(shell.window.as_ref(), &event);
        }
        #[cfg(all(target_os = "windows", feature = "wgpu"))]
        if self
            .embedded_views
            .as_mut()
            .is_some_and(|views| views.window_event(&event, self.modifiers, self.pointer_buttons))
        {
            return false;
        }
        match event {
            WindowEvent::CloseRequested => {
                if self.source.close_requested() {
                    if let Some(shell) = self.state.as_ref() {
                        shell.window().request_redraw();
                    }
                    return false;
                }
                self.state = None;
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::SurfaceResized(PhysicalSize { width, height }) => {
                let Some(shell) = self.state.as_mut() else {
                    return false;
                };
                // Queued events can describe intermediate extents. Configure
                // only the latest native size and avoid a redundant redraw.
                if width == 0 || height == 0 {
                    return false;
                }
                geometry_changed = shell.sync_surface_size();
                self.present_retry_pending = false;
                self.sync_window_metrics();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(shell) = self.state.as_mut() {
                    geometry_changed = shell.sync_surface_size()
                        || shell.scale_factor() != self.window_metrics.scale_factor;
                }
                self.present_retry_pending = false;
                self.sync_window_metrics();
            }
            WindowEvent::ThemeChanged(_) => {
                self.sync_window_metrics();
                if let Some(shell) = self.state.as_ref() {
                    shell.window().request_redraw();
                }
            }
            WindowEvent::Moved(_) => self.sync_window_metrics(),
            WindowEvent::Occluded(occluded) => {
                if occluded != self.window_metrics.occluded
                    && let Some(shell) = self.state.as_mut()
                {
                    shell.set_occluded(occluded, Instant::now());
                }
                // Keep the previous metrics intact until the change is dispatched.
                self.sync_window_metrics_with_occlusion(occluded);
                if !occluded {
                    if let Some(shell) = self.state.as_mut() {
                        shell.invalidate_presentation();
                    }
                    self.present_retry_pending = false;
                }
                if !occluded && let Some(shell) = self.state.as_ref() {
                    shell.window().request_redraw();
                }
            }
            WindowEvent::PointerMoved {
                device_id,
                position,
                primary,
                source,
            } => {
                let request = self.handle_pointer_motion(
                    PointerPhase::Move,
                    position,
                    pointer_source_properties(device_id, primary, &source),
                );
                if let Some(request) = request {
                    self.begin_outgoing_drag(event_loop, window_id, request);
                }
            }
            WindowEvent::PointerEntered {
                device_id,
                position,
                primary,
                kind,
            } => {
                let request = self.handle_pointer_motion(
                    PointerPhase::Enter,
                    position,
                    pointer_kind_properties(device_id, primary, kind),
                );
                if let Some(request) = request {
                    self.begin_outgoing_drag(event_loop, window_id, request);
                }
            }
            WindowEvent::PointerLeft {
                device_id,
                position,
                primary,
                kind,
            } => self
                .handle_pointer_left(position, pointer_kind_properties(device_id, primary, kind)),
            WindowEvent::PointerButton {
                device_id,
                position,
                primary,
                button,
                state,
                // Activation clicks are folded into regular pointer presses.
                is_macos_activation_click: _,
            } => {
                let properties = button_source_properties(device_id, primary, &button);
                self.handle_pointer_button(position, button, state, properties);
            }
            WindowEvent::MouseWheel { delta, phase, .. } => self.handle_wheel(delta, phase),
            WindowEvent::PinchGesture { delta, phase, .. } => {
                self.dispatch_event(UiEvent::Gesture(GestureEvent::Pinch {
                    position: None,
                    delta,
                    phase: gesture_phase(phase),
                }));
            }
            WindowEvent::PanGesture { delta, phase, .. } => {
                let scale = self
                    .state
                    .as_ref()
                    .map_or(1.0, |shell| shell.scale_factor());
                self.dispatch_event(UiEvent::Gesture(GestureEvent::Pan {
                    position: None,
                    delta_x: f64::from(delta.x) / scale,
                    delta_y: f64::from(delta.y) / scale,
                    phase: gesture_phase(phase),
                }));
            }
            WindowEvent::RotationGesture { delta, phase, .. } => {
                self.dispatch_event(UiEvent::Gesture(GestureEvent::Rotation {
                    position: None,
                    delta: f64::from(delta),
                    phase: gesture_phase(phase),
                }));
            }
            WindowEvent::DoubleTapGesture { .. } => {
                self.dispatch_event(UiEvent::Gesture(GestureEvent::DoubleTap));
            }
            WindowEvent::HoldGesture { phase, .. } => {
                self.dispatch_event(UiEvent::Gesture(GestureEvent::Hold {
                    position: None,
                    fingers: None,
                    phase: gesture_phase(phase),
                }));
            }
            WindowEvent::TouchpadPressure {
                pressure, stage, ..
            } => {
                self.dispatch_event(UiEvent::Gesture(GestureEvent::Pressure {
                    pressure: f64::from(pressure),
                    stage,
                }));
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                #[cfg(feature = "recording")]
                if self.recording.enabled()
                    && !is_synthetic
                    && self.modifiers == (Modifiers::CONTROL | Modifiers::SHIFT)
                    && event.physical_key
                        == winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::F9)
                {
                    if event.state == ElementState::Pressed
                        && !event.repeat
                        && let Some(shell) = self.state.as_ref()
                    {
                        let (width, height) = shell.size();
                        if self.recording.toggle([width, height]) {
                            shell.window().request_redraw();
                        }
                    }
                    return false;
                }
                let phase = match event.state {
                    ElementState::Pressed => KeyPhase::Down,
                    ElementState::Released => KeyPhase::Up,
                };
                // Winit reports ordinary composed text on KeyboardInput. IME
                // composition uses the separate Ime::Commit path below.
                let text = (event.state == ElementState::Pressed)
                    .then(|| {
                        committed_key_text(
                            event.text.as_deref(),
                            event.text_with_all_modifiers.as_deref(),
                            self.modifiers,
                            self.ime_composing,
                        )
                    })
                    .flatten();
                let response = self.dispatch_event(UiEvent::Key(KeyEvent {
                    phase,
                    key: logical_key_name(&event.logical_key),
                    key_without_modifiers: logical_key_name(&event.key_without_modifiers),
                    code: physical_key_name(event.physical_key),
                    text: event.text.as_deref().map(str::to_owned),
                    text_with_all_modifiers: event
                        .text_with_all_modifiers
                        .as_deref()
                        .map(str::to_owned),
                    location: key_location(event.location),
                    modifiers: self.modifiers,
                    repeat: event.repeat,
                    synthetic: is_synthetic,
                }));
                if let Some(text) = unconsumed_key_text(text, &response) {
                    self.dispatch_event(UiEvent::TextInput(text));
                }
            }
            WindowEvent::ModifiersChanged(state) => {
                self.set_modifiers(translate_modifiers(state.state()));
            }
            WindowEvent::Ime(event) => {
                let event = match event {
                    winit::event::Ime::Enabled => ImeEvent::Enabled,
                    winit::event::Ime::Preedit(text, cursor) => ImeEvent::Preedit { text, cursor },
                    winit::event::Ime::Commit(text) => ImeEvent::Commit(text),
                    winit::event::Ime::DeleteSurrounding {
                        before_bytes,
                        after_bytes,
                    } => ImeEvent::DeleteSurrounding {
                        before_bytes,
                        after_bytes,
                    },
                    winit::event::Ime::Disabled => ImeEvent::Disabled,
                };
                self.dispatch_event(UiEvent::Ime(event));
            }
            WindowEvent::Focused(focused) => {
                self.dispatch_focus_change(focused);
                self.sync_window_metrics();
            }
            WindowEvent::OutgoingDragDropped { id, action } => {
                self.finish_outgoing_drag(id, native_drag::OutgoingResult::Dropped(action));
            }
            WindowEvent::OutgoingDragCanceled { id } => {
                self.finish_outgoing_drag(id, native_drag::OutgoingResult::Canceled);
            }
            WindowEvent::DragEntered { id, position } => {
                self.incoming_drag_entered(event_loop, id, position);
            }
            WindowEvent::DragPosition {
                id,
                position,
                proposed_action,
            } => {
                self.incoming_drag_moved(event_loop, id, position, proposed_action);
            }
            WindowEvent::DragLeft { id } => self.incoming_drag_left(id),
            WindowEvent::DragDropped {
                id,
                proposed_action,
            } => {
                self.incoming_drag_dropped(event_loop, id, proposed_action);
            }
            WindowEvent::DataTransferReceived { id, serial, value } => {
                self.incoming_drag_data(id, serial, value.as_ref());
            }
            _ => {}
        }
        geometry_changed
    }

    pub(super) fn service_frame_wake(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        now: Instant,
    ) -> WindowWake {
        let wake = self.service_frame_deadline(now);
        if let Some(window) = self.state.as_ref().map(|shell| shell.window().id())
            && let Some(request) = self.source.take_native_drag()
        {
            self.begin_outgoing_drag(event_loop, window, request);
            if let Some(shell) = &self.state {
                shell.window().request_redraw();
            }
        }
        wake
    }

    fn service_frame_deadline(&mut self, now: Instant) -> WindowWake {
        let mut wake = self.next_frame_wake(now);
        if wake.frame != FrameWake::Redraw {
            #[cfg(target_os = "linux")]
            self.wayland_lead.cancel();
            return wake;
        }
        // Keep the normal compositor callback armed. Winit coalesces
        // requests while that callback is outstanding.
        if let Some(shell) = &self.state {
            shell.window().request_redraw();
        }
        wake.frame = FrameWake::Idle;
        #[cfg(target_os = "linux")]
        {
            let continuous = self.source.has_anim();
            #[cfg(feature = "wgpu")]
            if continuous
                && self.wayland_lead.pipelined
                && let Some(shell) = &self.state
            {
                shell.renderer.prepare_wayland_frame();
            }
            wake.frame = self.wayland_lead.poll(now, continuous);
            if wake.frame == FrameWake::Redraw {
                #[cfg(feature = "wgpu")]
                if let Some(shell) = &mut self.state
                    && !shell.renderer.wayland_frame_ready()
                {
                    // The regular redraw is still armed; readiness wakes the host.
                    wake.frame = FrameWake::Idle;
                    return wake;
                }
                self.redraw();
                // A speculative presentation must never schedule another.
                self.wayland_lead.cancel();
                return self.next_frame_wake(Instant::now());
            }
        }
        wake
    }

    fn next_frame_wake(&mut self, now: Instant) -> WindowWake {
        let maintenance = self.state.as_mut().and_then(|shell| shell.maintain(now));
        let visible = self.state.is_some()
            && self.lifecycle.presence() == WindowPresence::Visible
            && !self.window_metrics.occluded;
        if let Some(shell) = &self.state
            && shell.renderer.device_lost()
        {
            shell.animation_frame_ready(false);
            let frame = self
                .gpu_recovery
                .wake(now, visible || shell.initial_show_pending());
            return WindowWake { frame, maintenance };
        }
        let source_animation = self.source.has_anim();
        let fallback = self.state.as_ref().and_then(Shell::presentation_deadline);
        let waits_for_tick = self
            .state
            .as_ref()
            .is_some_and(Shell::presentation_waits_for_display);
        let source_deadline = (!source_animation || fallback.is_some())
            .then(|| self.source.animation_deadline())
            .flatten();
        let (has_animation, deadline) =
            presentation_work(source_animation, source_deadline, fallback);
        let mut wake = scheduled_frame_wake(
            visible,
            has_animation,
            self.skipped_present_deadline,
            deadline,
            &mut self.scheduled_frame_deadline,
            now,
            self.state
                .as_ref()
                .is_some_and(Shell::surface_acquire_pending),
        );
        if let Some(shell) = &self.state {
            let waiting = waits_for_tick && visible;
            let ready =
                shell.animation_frame_ready(waiting || has_animation && wake == FrameWake::Redraw);
            wake = display_wait_wake(wake, has_animation, waiting, ready);
        }
        WindowWake {
            frame: wake,
            maintenance,
        }
    }

    pub(super) fn drain_proxy_wake_up(&mut self) -> bool {
        let changed = self.poll_background_work();
        if changed && let Some(shell) = self.state.as_ref() {
            shell.window().request_redraw();
        }
        changed
    }
}
