use super::*;
use plico_window::{WindowEvent, WindowEvents};
use sctk::reexports::calloop::Dispatcher;
use wayland_client::{QueueHandle, globals::GlobalList};

/// One connection and event queue for all application windows.
pub struct WaylandLoop {
    event_loop: EventLoop<'static, State>,
    wayland_source: Dispatcher<'static, WaylandSource<State>, State>,
    pub(super) state: State,
    pub(super) conn: Connection,
    pub(super) globals: Arc<GlobalList>,
    pub(super) qh: QueueHandle<State>,
    pub(super) shell: XdgShell,
    pub(super) layer_shell: Option<LayerShell>,
    wake: WakeCallback,
    startup_token: Option<String>,
    commands: Vec<WindowCommand>,
    input_batch: plico_window::WindowEvents,
}

impl WaylandLoop {
    pub fn connect() -> Result<Self, Whatever> {
        let conn = Connection::connect_to_env().whatever_context("Connect to Wayland")?;
        Self::from_connection(conn)
    }

    pub(super) fn from_connection(conn: Connection) -> Result<Self, Whatever> {
        let (globals, queue) =
            registry_queue_init::<State>(&conn).whatever_context("Read Wayland globals")?;
        let qh = queue.handle();
        let event_loop = EventLoop::<State>::try_new().whatever_context("Create event loop")?;
        let handle = event_loop.handle();
        let wayland_source = Dispatcher::new(WaylandSource::new(conn.clone(), queue), |_, q, s| {
            q.dispatch_pending(s)
        });
        handle
            .register_dispatcher(wayland_source.clone())
            .whatever_context("Register Wayland queue")?;
        let (wake, wake_source) = ping::make_ping().whatever_context("Create wake source")?;
        handle
            .insert_source(wake_source, |_, _, state| {
                for w in state.windows.values_mut() {
                    w.dirty = true;
                }
            })
            .map_err(|e| e.error)
            .whatever_context("Register wake source")?;
        let compositor =
            CompositorState::bind(&globals, &qh).whatever_context("Bind wl_compositor")?;
        let shell = XdgShell::bind(&globals, &qh).whatever_context("Bind xdg_wm_base")?;
        let layer_shell = LayerShell::bind(&globals, &qh).ok();
        let globals = Arc::new(globals);
        let mut state = State {
            registry: RegistryState::new(&globals),
            output: OutputState::new(&globals, &qh),
            sub: sctk::subcompositor::SubcompositorState::bind(
                compositor.wl_compositor().clone(),
                &globals,
                &qh,
            )
            .ok()
            .map(Arc::new),
            compositor: Arc::new(compositor),
            shm: sctk::shm::Shm::bind(&globals, &qh).whatever_context("Bind wl_shm for cursors")?,
            cursor_shapes: CursorShapeManager::bind(&globals, &qh).ok(),
            handle,
            devices: vec![],
            next_seat: 0,
            globals: globals.clone(),
            blur: blur::BlurManager::bind(&globals, &qh),
            exporter: dialog_parent::Exporter::bind(&globals, &qh),
            activation: globals.bind(&qh, 1..=1, ()).ok(),
            idle: globals.bind(&qh, 1..=1, ()).ok(),
            windows: HashMap::new(),
        };
        state.bind_initial_seats(&qh);
        Ok(Self {
            event_loop,
            wayland_source,
            state,
            conn,
            globals,
            qh,
            shell,
            layer_shell,
            wake: Arc::new(move || wake.ping()),
            startup_token: std::env::var("XDG_ACTIVATION_TOKEN")
                .ok()
                .filter(|s| activation::valid(s)),
            commands: vec![],
            input_batch: Default::default(),
        })
    }
    pub(super) fn sync_outputs(&mut self) -> Result<(), Whatever> {
        self.wayland_source
            .as_source_mut()
            .queue()
            .roundtrip(&mut self.state)
            .whatever_context("Read overlay outputs")?;
        Ok(())
    }
    pub(super) fn mount(
        &mut self,
        key: Key,
        surface: Arc<Surface>,
        options: WindowOptions,
        modal_hint: Option<modal::Hint>,
    ) {
        let size = options.initial_inner_size;
        let size_hints = decor::SizeHints::new(&options, size, (0, 0));
        if let Some(window) = surface.role.window() {
            size_hints.apply(window);
        }
        surface.role.wl_surface().commit();
        self.state.windows.insert(
            key,
            Toplevel {
                idle_inhibitor: None,
                _modal_hint: modal_hint,
                mode_requests: Default::default(),
                monitor: None,
                title: None,
                dialog_parent: surface.role.window().map(|_| {
                    dialog_parent::Export::new(
                        self.state.exporter.as_ref(),
                        surface.role.wl_surface(),
                        &self.qh,
                    )
                }),
                render: WindowFrame::default(),
                blur: self
                    .state
                    .blur
                    .as_ref()
                    .filter(|_| {
                        options.background == plico_platform::window::WindowBackground::Blurred
                    })
                    .and_then(|b| b.create(surface.role.wl_surface(), &self.qh)),
                previous: None,
                surface,
                configure: None,
                floating_size: size,
                size_hints,
                grips: Vec::new(),
                frame_scale: 0.,
                fractional_preferred: false,
                frame: None,
                options,
                events: Default::default(),
                last_seat: None,
                focused_seats: vec![],
                selection: Default::default(),
                configured: false,
                mapped: false,
                activation: Default::default(),
                close: false,
                dirty: true,
                metrics: WindowMetrics {
                    window_key: key,
                    logical_width: size.0.max(1),
                    logical_height: size.1.max(1),
                    scale_factor: 1.,
                    ..Default::default()
                },
            },
        );
    }
    fn open_window(
        &mut self,
        key: Key,
        options: WindowOptions,
        parent: Option<&sctk::shell::xdg::window::Window>,
    ) -> Result<(), Whatever> {
        if self.state.windows.contains_key(&key) {
            snafu::whatever!("Window key already mounted");
        }
        let mut options = options.normalized();
        let (width, height) = options.initial_inner_size;
        if surface::buffer_size(width, height, 1.).is_none() {
            snafu::whatever!("Window exceeds Wayland fixed-point range");
        }
        if self.layer_shell.is_some() && layer::uses_overlay(&options) {
            if parent.is_some() {
                snafu::whatever!("Modal child must be a toplevel");
            }
            return self.open_overlay(key, options);
        }
        let compositor = &self.state.compositor;
        let shell = &self.shell;
        let globals = &self.globals;
        let qh = &self.qh;
        options.title.retain(|c| c != '\0');
        let decorations = if decor::prefer_server_decorations(&options) {
            WindowDecorations::RequestServer
        } else {
            WindowDecorations::RequestClient
        };
        let window = shell.create_window(compositor.create_surface(qh), decorations, qh);
        window.set_title(options.title.clone());
        if let Some(id) = app_id(&options) {
            window.set_app_id(id);
        }
        if let Some(icon) = &options.icon
            && let Ok(manager) = globals.bind::<icon::Manager, _, _>(qh, 1..=1, ())
        {
            icon::apply(&manager, &window, icon, &self.state.shm, qh);
            manager.destroy();
        }
        if options.input_mode == plico_renderer::WindowInputMode::Passthrough {
            let region = sctk::compositor::Region::new(compositor.as_ref())
                .whatever_context("Create input region")?;
            window
                .wl_surface()
                .set_input_region(Some(region.wl_region()));
        }
        if options.maximized {
            window.set_maximized();
        }
        if options.fullscreen {
            window.set_fullscreen(None);
        }
        // Set both before the initial commit that requests shell configuration.
        let modal_hint = parent.and_then(|parent| {
            window.set_parent(Some(parent));
            modal::Hint::bind(globals, &window, qh)
        });
        let surface = Arc::new(Surface::new(
            self.conn.clone(),
            surface::Role::Window(window),
            compositor.clone(),
            globals,
            qh,
        ));

        let activate = options.activate_on_show;
        self.mount(key, surface, options, modal_hint);
        if activate && let Some(token) = self.startup_token.take() {
            self.activate_with_token(key, &token);
        }
        Ok(())
    }
}
pub(super) fn app_id(options: &WindowOptions) -> Option<String> {
    if let Some(id) = options.app_id.as_deref().filter(|s| icon::valid_name(s)) {
        return Some(id.to_owned());
    }
    std::env::current_exe()
        .ok()?
        .file_stem()?
        .to_str()
        .filter(|s| icon::valid_name(s))
        .map(str::to_owned)
}
impl Driver for WaylandLoop {
    fn activate_with_token(&mut self, key: Key, token: &str) -> bool {
        self.apply_activation_token(key, token)
    }
    fn clipboard(&self, key: Key) -> Option<std::rc::Rc<dyn plico_window::Clipboard>> {
        Some(self.state.windows.get(&key)?.selection.clone())
    }
    fn wake(&self) -> WakeCallback {
        self.wake.clone()
    }
    fn open(&mut self, key: Key, options: WindowOptions) -> Result<(), Whatever> {
        self.open_window(key, options, None)
    }
    fn open_modal(&mut self, key: Key, owner: Key, options: WindowOptions) -> Result<(), Whatever> {
        let Some(parent) = self
            .state
            .windows
            .get(&owner)
            .and_then(|window| window.surface.role.window())
            .cloned()
        else {
            snafu::whatever!("Modal parent is not a live toplevel");
        };
        self.open_window(key, options, Some(&parent))
    }
    fn remove(&mut self, key: Key) -> WindowEvents {
        let state = &mut self.state;
        for d in &mut state.devices {
            if d.ime_target == Some(key) {
                d.ime_target = None;
                if let Some(window) = state.windows.get_mut(&key) {
                    let mut events = window.input_from(d.id);
                    d.ime.deactivate_legacy(&d.seat, &mut events);
                    d.ime.sync(None, &mut events);
                    d.ime.leave(&mut events);
                }
            }
            if d.keyboard_target == Some(key) {
                d.keyboard_leave(&mut state.windows);
            }
            if d.pointer_target == Some(key) {
                d.cancel_scroll(&mut state.windows);
                d.cancel_surface_pointer(&mut state.windows);
            }
            d.constraint.release(key);
            d.primary.remove(key);
            d.drag.remove(key, &mut state.windows, &state.handle);
            d.cancel_surface_contacts(key, &mut state.windows);
            d.gestures.cancel(&mut state.windows, d.id, Some(key));
            d.remove_surface_tablet(key, &mut state.windows);
            d.input.remove(key);
        }
        let Some(mut window) = state.windows.remove(&key) else {
            return WindowEvents::default();
        };
        input::retain_teardown_events(&mut window.events);
        std::mem::take(&mut window.events)
    }
    fn dispatch(&mut self, timeout: Option<Duration>) -> Result<(), Whatever> {
        let cursor_deadline = self
            .state
            .devices
            .iter()
            .flat_map(|seat| [seat.input.cursor_deadline(), seat.tablet.cursor_deadline()])
            .flatten()
            .min();
        let now = Instant::now();
        let timeout = [self.state.next_key_repeat(), cursor_deadline]
            .into_iter()
            .flatten()
            .map(|deadline| deadline.saturating_duration_since(now))
            .chain(timeout)
            .min();
        self.event_loop
            .dispatch(timeout, &mut self.state)
            .whatever_context("Dispatch Wayland events")?;
        self.state.repeat_keys();
        if cursor_deadline.is_some_and(|t| t <= Instant::now()) {
            let now = Instant::now();
            for seat in &mut self.state.devices {
                seat.input.animate_cursor(now);
                seat.tablet.animate_cursors(now);
            }
        }
        Ok(())
    }
    fn request_redraw(&mut self, key: Key) {
        if let Some(w) = self.state.windows.get_mut(&key) {
            w.dirty = true;
        }
    }
    fn command(&mut self, key: Key, cmd: WindowCommand) {
        if matches!(cmd, WindowCommand::Show | WindowCommand::RequestAttention) {
            self.request_activation(key, cmd == WindowCommand::RequestAttention);
            return;
        }
        if cmd == WindowCommand::StartDragging {
            if let Some(win) = self
                .state
                .windows
                .get(&key)
                .and_then(|w| w.surface.role.window())
                && let Some(grab) = self
                    .state
                    .devices
                    .iter_mut()
                    .filter_map(|d| Some((d.input.latest_press(key)?.at, d)))
                    .max_by_key(|(at, _)| *at)
                    .and_then(|(_, d)| d.input.take_press(key, None))
            {
                win.move_(&grab.seat, grab.serial);
            }
            return;
        }
        if let Some(w) = self.state.windows.get_mut(&key) {
            let restyle =
                matches!(cmd, WindowCommand::SetDecorations(value) if value!=w.options.decorations);
            w.command(cmd, &self.qh);
            // Client-only compositors need not send a new configure in
            // response to a local decoration change. Keep the client size.
            if restyle && let Some(mut c) = w.configure.clone() {
                c.new_size = (None, None);
                w.configure_decorations(
                    &self.qh,
                    &c,
                    &self.state.shm,
                    &self.state.compositor,
                    self.state.sub.as_ref(),
                );
                w.previous = None;
                w.dirty = true;
            }
        }
    }
    fn timeout(&self, key: Key, source: &dyn FrameSource) -> Option<Duration> {
        let state = self.state.windows.get(&key)?;
        // A suspended surface can stop receiving frame callbacks indefinitely.
        // Drain explicit work even with a pending callback, but park animation.
        if state.mapped && state.metrics.occluded {
            return if state.dirty || state.close || !state.events.is_empty() {
                Some(Duration::ZERO)
            } else {
                state.render.maintenance()
            };
        }
        let deadline = source.animation_deadline();
        let ready = state.configured && !state.surface.frame_pending();
        let maintenance = state.render.maintenance();
        let now = Instant::now();
        let redraw = if (state.configured && !state.events.is_empty()) || state.close {
            Some(Duration::ZERO)
        } else if ready && (state.dirty || source.has_anim()) {
            state.render.redraw_delay(now)
        } else if ready {
            deadline.map(|t| t.saturating_duration_since(now))
        } else {
            None
        };
        redraw.into_iter().chain(maintenance).min()
    }
    /// Return true for a close request. The shell decides whether to veto it.
    fn tick(&mut self, key: Key, host: &mut dyn Host) -> Result<bool, Whatever> {
        let Some(state) = self.state.windows.get_mut(&key) else {
            return Ok(false);
        };
        let deadline = host.source().animation_deadline();
        let input_batch = &mut self.input_batch;

        if std::mem::take(&mut state.close) {
            return Ok(true);
        }
        if !state.configured {
            return Ok(false);
        }
        state.dirty |= state.render.maintain(host)?;
        host.update_metrics(&mut state.metrics);
        state.surface.update(&mut state.metrics)?;

        if state.previous != Some(state.metrics) {
            if state.mapped
                && state
                    .previous
                    .is_some_and(|m| m.occluded != state.metrics.occluded)
            {
                state.render.set_occluded(state.metrics.occluded);
            }
            state.sync_regions(&self.state.compositor);
            host.dispatch(UiEvent::WindowMetrics(state.metrics));
            state.previous = Some(state.metrics);
            state.dirty = true;
        }
        state.draw_decorations();
        let mut suppress_text = None;
        std::mem::swap(input_batch, &mut state.events);
        let mut outgoing = None;
        use plico_renderer::{GestureEvent, UiEvent::Gesture};
        let selection = state.selection.clone();
        let mut pending = input_batch.0.drain(..);
        while let Some(WindowEvent { seat, event, stamp }) = pending.next() {
            // The Wayland pinch decoder queues pan, magnification and rotation
            // consecutively. A native child that owns the pinch owns all three.
            if let Gesture(GestureEvent::Pan { phase, .. }) = &event
                && let [
                    WindowEvent {
                        seat: pinch_seat,
                        event:
                            Gesture(GestureEvent::Pinch {
                                position,
                                delta,
                                phase: pinch_phase,
                            }),
                        ..
                    },
                    WindowEvent {
                        seat: rotation_seat,
                        event:
                            Gesture(GestureEvent::Rotation {
                                phase: rotation_phase,
                                ..
                            }),
                        ..
                    },
                    ..,
                ] = pending.as_slice()
                && seat == *pinch_seat
                && seat == *rotation_seat
                && phase == pinch_phase
                && phase == rotation_phase
                && host.trackpad_pinch(seat, *position, *delta, *phase)
            {
                pending.next();
                pending.next();
                continue;
            }
            if suppress_text.take() == Some(seat) && matches!(event, UiEvent::TextInput(_)) {
                continue;
            }
            host.source()
                .prepare_for_input(&mut state.render.text, &event)
                .whatever_context("Prepare input")?;
            for device in &mut self.state.devices {
                device.primary.cancel_stale_paste(key, &event);
            }
            let Some(d) = self.state.devices.iter_mut().find(|d| d.id == seat) else {
                if matches!(stamp, InputStamp::Ime(_)) {
                    continue;
                }
                // A queued cancellation must not inherit another seat's clipboard.
                let _selection = selection.for_event(None);
                state.last_seat = None;
                let response = if let InputStamp::ImeDisabled(client) = stamp {
                    host.dispatch_ime(plico_renderer::ImeEvent::Disabled, client)
                } else {
                    host.dispatch_with_window_move(event, &mut |_| false)
                };
                state.dirty |= response.request_redraw;
                continue;
            };
            let ime_client = match stamp {
                InputStamp::Ime(session) => {
                    if d.ime_target != Some(key) {
                        continue;
                    }
                    let Some(client) = host.native_ime_state().map(|s| s.client_id) else {
                        continue;
                    };
                    if !d.ime.accepts_edit(session, Some(client)) {
                        continue;
                    }
                    Some(client)
                }
                InputStamp::ImeDisabled(client) => Some(client),
                _ => None,
            };
            let keyboard_event = matches!(event, UiEvent::Focus(_) | UiEvent::ModifiersChanged(_));
            let _selection = selection.for_event(
                (!keyboard_event || d.keyboard_target == Some(key)).then_some(&d.clipboard),
            );
            state.last_seat = Some(seat);
            let pointer_down = matches!(&event, UiEvent::Pointer(p) if p.phase == plico_renderer::PointerPhase::Down);
            let may_change_ime = pointer_down
                || matches!(&event, UiEvent::Key(k) if k.phase == plico_renderer::KeyPhase::Down)
                || matches!(&event, UiEvent::Focus(_));
            let reset_ime = pointer_down && d.ime_target == Some(key) && d.ime.composing();
            let drag = match &event {
                UiEvent::NativeDrag(plico_renderer::NativeDragEvent::Hover(info)) => {
                    Some((info.id, false))
                }
                UiEvent::NativeDrag(plico_renderer::NativeDragEvent::RequestDrop(info)) => {
                    Some((info.id, true))
                }
                _ => None,
            };
            let drop_received = match &event {
                UiEvent::NativeDrag(plico_renderer::NativeDragEvent::Drop {
                    id,
                    drop: Some(_),
                }) => Some(*id),
                _ => None,
            };
            let may_change_selection = d.primary.observe(key, &event, host);
            let pointer = match &event {
                UiEvent::Pointer(p) => Some(p.properties),
                _ => None,
            };
            let response = if matches!(&event, UiEvent::Pointer(p) if p.phase == plico_renderer::PointerPhase::Move)
            {
                host.dispatch_with_window_move(event, &mut |pointer| {
                    let Some(window) = state.surface.role.window() else {
                        return false;
                    };
                    let Some(grab) = stamp
                        .press_serial()
                        .and_then(|serial| d.input.take_pointer_press(key, pointer, serial))
                    else {
                        return false;
                    };
                    window.move_(&grab.seat, grab.serial);
                    true
                })
            } else {
                match (ime_client, event) {
                    (Some(client), UiEvent::Ime(ime)) => host.dispatch_ime(ime, client),
                    (_, event) => host.dispatch(event),
                }
            };
            if let Some((id, dropped)) = drag {
                d.drag.respond(
                    &self.state.handle,
                    state,
                    id,
                    dropped,
                    response.native_drop.unwrap_or_default(),
                );
            }
            if let Some(id) = drop_received {
                d.drag.acknowledge(key, id, response.handled);
            }
            outgoing = outgoing.or(response.start_native_drag.map(|request| {
                (
                    Some(drag::Trigger {
                        seat,
                        pointer,
                        press_serial: stamp.press_serial(),
                    }),
                    request,
                )
            }));
            if reset_ime {
                if d.ime.legacy_input() {
                    d.ime
                        .deactivate_legacy(&d.seat, &mut state.input_from(seat));
                    d.ime_target = None;
                } else {
                    d.ime.sync(None, &mut state.input_from(seat));
                }
            }
            // The editor is shared across seats. Publish this event's
            // selection before the next input can change it.
            if may_change_selection && d.keyboard_target == Some(key) {
                d.primary.publish(&self.qh, key, host.source());
            }
            suppress_text = response.consume_key_text.then_some(seat);
            state.dirty |= response.request_redraw;
            if may_change_ime {
                sync_ime(&mut self.state.devices, key, state, host);
            }
        }
        drop(pending);
        for d in &mut self.state.devices {
            if d.primary.deliver(key, host) {
                state.dirty = true;
                if d.keyboard_target == Some(key) {
                    d.primary.publish(&self.qh, key, host.source());
                }
            }
        }
        if let Some((trigger, req)) =
            outgoing.or_else(|| host.source().take_native_drag().map(|r| (None, r)))
        {
            drag::begin(trigger, &mut self.state, key, host, &self.qh, req);
        }
        let state = self.state.windows.get_mut(&key).unwrap();
        for d in &mut self.state.devices {
            if d.tablet.has_tools() {
                d.tablet.update_cursor(
                    key,
                    host.source().pointer_cursor(),
                    &tablet::CursorHost {
                        conn: &self.conn,
                        queue: &self.qh,
                        compositor: &self.state.compositor,
                        shm: &self.state.shm,
                        scale: state.metrics.scale_factor,
                    },
                );
            }
            if d.pointer_target == Some(key) {
                let mut cursor = host.source().pointer_cursor();
                if let Some(pointer) = d.input.pointer() {
                    let mode = if d.keyboard_target == Some(key) {
                        host.source().pointer_constraint()
                    } else {
                        plico::PointerConstraint::Free
                    };
                    if d.constraint.sync(
                        key,
                        mode,
                        state.surface.role.wl_surface(),
                        pointer,
                        &self.qh,
                    ) {
                        cursor = plico::CursorStyle::Hidden;
                    }
                }
                d.input
                    .update_cursor(state.surface.connection(), cursor, &self.state.shm);
            }
        }
        if self.poll_host(key, host) {
            return Ok(false);
        }
        let state = self.state.windows.get_mut(&key).unwrap();

        if state.close {
            return Ok(false);
        }
        state.sync_idle_inhibit(
            host.source().inhibit_display_idle(),
            self.state.idle.as_ref(),
            &self.qh,
        );
        if state.mapped && state.metrics.occluded {
            if std::mem::take(&mut state.dirty) {
                state.render.settle_occluded(host, state.metrics)?;
            }
            sync_ime(&mut self.state.devices, key, state, host);
            self.poll_host(key, host);
            return Ok(false);
        }
        state.dirty |= host.source().has_anim() || deadline.is_some_and(|t| t <= Instant::now());
        if !state.dirty {
            sync_ime(&mut self.state.devices, key, state, host);
        }
        if state.surface.frame_pending()
            || !state.dirty
            || state.render.redraw_delay(Instant::now()) != Some(Duration::ZERO)
        {
            return Ok(false);
        }
        let result = state.render.draw(
            host,
            state.surface.clone(),
            state.options.linux_csd || state.options.background.requires_alpha(),
            state.metrics,
            &self.wake,
        )?;
        sync_ime(&mut self.state.devices, key, state, host);
        state.dirty = matches!(result, Present::Deferred);
        if matches!(result, Present::Submitted) && !state.mapped {
            state.mapped = true;
            state.activate_after_map(self.state.activation.as_ref());
            state.sync_idle_inhibit(
                host.source().inhibit_display_idle(),
                self.state.idle.as_ref(),
                &self.qh,
            );
        }
        let skipped = matches!(result, Present::Unchanged);
        if self.poll_host(key, host) {
            return Ok(false);
        }
        if skipped && host.source().has_anim() {
            let state = self.state.windows.get_mut(&key).unwrap();
            // Identical animation samples can skip rendering. Still pace
            // the next sample using a callback on the current buffer.
            state.surface.request_tick();
        }
        if let Some(req) = host.source().take_native_drag() {
            drag::begin(None, &mut self.state, key, host, &self.qh, req);
        }
        Ok(false)
    }

    fn dialog_parent(&self, key: Key) -> Option<plico_window::DialogParent> {
        Some(
            self.state
                .windows
                .get(&key)?
                .dialog_parent
                .as_ref()?
                .parent
                .clone(),
        )
    }
    fn supports_display_idle_inhibition(&self) -> bool {
        self.state.idle.is_some()
    }
    fn raw_handle(&self, key: Key) -> Option<raw_window_handle::RawWindowHandle> {
        use raw_window_handle::HasWindowHandle;
        Some(
            self.state
                .windows
                .get(&key)?
                .surface
                .window_handle()
                .ok()?
                .as_raw(),
        )
    }
    fn keyboard_focused(&self, key: Key, seat: Option<u32>) -> bool {
        self.state.windows.get(&key).is_some_and(|w| match seat {
            Some(seat) => w.focused_seats.iter().any(|&(id, _)| id == seat),
            None => !w.focused_seats.is_empty(),
        })
    }
    fn resize(&mut self, key: Key, width: u32, height: u32) -> bool {
        let Some(w) = self.state.windows.get_mut(&key) else {
            return false;
        };
        if width == 0 || height == 0 {
            return false;
        }
        let min = w.options.min_inner_size.unwrap_or((1, 1));
        let max = w.options.max_inner_size.unwrap_or((u32::MAX, u32::MAX));
        let size = (width.clamp(min.0, max.0), height.clamp(min.1, max.1));
        if surface::buffer_size(size.0, size.1, w.metrics.scale_factor).is_none() {
            return false;
        }
        if let surface::Role::Layer(layer) = &w.surface.role {
            w.floating_size = size;
            layer.set_size(size.0, size.1);
            layer.wl_surface().commit();
            return true;
        }
        if w.surface.role.window().is_none()
            || !w.configure.as_ref().map_or_else(
                || !w.options.maximized && !w.options.fullscreen,
                decor::is_floating,
            )
        {
            return false;
        }
        w.floating_size = size;
        (w.metrics.logical_width, w.metrics.logical_height) = size;
        w.configure_grips(&self.qh, &self.state.shm, self.state.sub.as_deref());
        w.update_geometry();
        w.dirty = true;
        true
    }
    fn windowed_size(&self, key: Key) -> Option<(u32, u32)> {
        let w = self.state.windows.get(&key)?;
        (!matches!(w.surface.role, surface::Role::Popup(_))).then_some(w.floating_size)
    }
    fn place_top_right(&mut self, key: Key, margin: u32) -> bool {
        self.anchor_top_right(key, margin)
    }
    fn window_mode(&self, key: Key) -> Option<plico_window::WindowMode> {
        let window = self.state.windows.get(&key)?;
        window.surface.role.window()?;
        Some(window.window_mode())
    }
    fn capture(&mut self, key: Key) -> Result<([u32; 2], Vec<u8>), String> {
        let w = self
            .state
            .windows
            .get_mut(&key)
            .ok_or("Window unavailable")?;
        let capture = w.render.capture(w.metrics);
        if w.mapped && w.metrics.occluded {
            w.render.set_occluded(true);
        } else {
            w.dirty = true;
        }
        capture
    }
    fn events(&mut self, key: Key) -> Option<&mut plico_window::WindowEvents> {
        Some(&mut self.state.windows.get_mut(&key)?.events)
    }

    fn supports_transparency(&self, key: Key) -> bool {
        self.state
            .windows
            .get(&key)
            .is_some_and(|w| w.render.supports_transparency())
    }
    fn monitor_size(&self, key: Key) -> Option<[u32; 2]> {
        Some(self.state.windows.get(&key)?.monitor.as_ref()?.size)
    }
    fn monitor_refresh_millihertz(&self, key: Key) -> Option<u32> {
        self.state
            .windows
            .get(&key)?
            .monitor
            .as_ref()?
            .refresh_millihertz
    }

    fn text(&mut self, key: Key) -> Option<&mut TextContext> {
        Some(&mut self.state.windows.get_mut(&key)?.render.text)
    }
    fn popup(
        &mut self,
        key: Key,
        owner: Key,
        opts: WindowOptions,
        at: [i32; 2],
        rtl: bool,
    ) -> Result<Option<u32>, Whatever> {
        self.open_popup(key, owner, opts, at, rtl)
    }
}
impl WaylandLoop {
    fn poll_host(&mut self, key: Key, host: &mut dyn Host) -> bool {
        let mut commands = std::mem::take(&mut self.commands);
        self.state.windows.get_mut(&key).unwrap().dirty |= host.poll(&mut commands);
        for command in commands.drain(..) {
            self.command(key, command);
        }
        self.commands = commands;
        host.exiting()
    }
}

fn sync_ime(devices: &mut [Devices], key: Key, w: &mut Toplevel, host: &mut dyn Host) {
    for d in devices {
        if d.ime.legacy_input() && d.keyboard_target == Some(key) {
            let surface = w.surface.role.wl_surface().clone();
            d.ime_target = d
                .ime
                .sync_legacy(
                    host.native_ime_state(),
                    &d.seat,
                    &surface,
                    &mut w.input_from(d.id),
                )
                .then_some(key);
        } else if d.ime_target == Some(key) && d.ime.entered() {
            d.ime.sync(host.native_ime_state(), &mut w.input_from(d.id));
        }
    }
}
