//! Experimental single-window UIKit host backed by Metal.
#![cfg(target_os = "ios")]

mod accessibility;
mod effects;
mod native;

use native::{Action, Native};
use objc2_ui_kit::{
    UIAccessibilityDarkerSystemColorsEnabled, UIAccessibilityIsReduceMotionEnabled,
    UIAccessibilityIsReduceTransparencyEnabled,
};
use plico_renderer::{GestureEvent, GesturePhase, KeyEvent, KeyPhase, WakeCallback};
use winit::{event::TouchPhase, platform::ios::WindowExtIOS};

use plico_renderer::{
    AppLifecycleEvent, FrameSource, Point, PointerButton, PointerEvent, PointerId, PointerPhase,
    PointerProperties, PointerType, Scene, TextContext, UiEvent, WindowMetrics,
};
use plico_tree::{TreeSource, TreeView};
use plico_wgpu::WgpuWindow;
use std::{collections::HashMap, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    event::{ButtonSource, ElementState, PointerKind, PointerSource, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

/// Start UIKit on the main thread. Supply an application-owned font for portable text.
pub fn run(view: impl TreeView + 'static, font: &[u8]) -> Result<(), winit::error::EventLoopError> {
    let events = EventLoop::new()?;
    let proxy = events.create_proxy();
    let mut source = TreeSource::with_clock(view, plico::SystemClock::default());
    let wake: WakeCallback = Arc::new(move || proxy.wake_up());
    source.set_wake_callback(wake.clone());
    source.set_semantics_enabled(true);
    let mut text = TextContext::new();
    text.load_font(font.to_vec());
    events.run_app(Host {
        surface: None,
        wake,
        source,
        text,
        scene: Scene::new(),
        touches: HashMap::new(),
        suspended: false,
    })
}

struct Surface {
    native: Native,
    gpu: WgpuWindow,
    window: Arc<dyn Window>,
    metrics: Option<WindowMetrics>,
}

struct Host<V: TreeView> {
    surface: Option<Surface>,
    wake: WakeCallback,
    source: TreeSource<V>,
    text: TextContext,
    scene: Scene,
    touches: HashMap<PointerId, PointerEvent>,
    suspended: bool,
}

impl<V: TreeView> Host<V> {
    fn cancel_touches(&mut self) {
        for (_, contact) in self.touches.drain() {
            self.source
                .dispatch(&mut self.text, end_contact(contact, PointerPhase::Cancel));
        }
    }

    fn draw(&mut self) {
        let Some(surface) = &mut self.surface else {
            return;
        };
        let window = &surface.window;
        let scale = window.scale_factor();
        let size = window.surface_size();
        if self.suspended || size.width == 0 || size.height == 0 {
            return;
        }
        let logical = size.to_logical::<f32>(scale);
        let edges = window.safe_area();
        let mut metrics = WindowMetrics {
            physical_width: size.width,
            physical_height: size.height,
            logical_width: logical.width.round() as u32,
            logical_height: logical.height.round() as u32,
            scale_factor: scale,
            focused: window.has_focus(),
            reduced_motion: UIAccessibilityIsReduceMotionEnabled(),
            reduced_transparency: UIAccessibilityIsReduceTransparencyEnabled(),
            high_contrast: UIAccessibilityDarkerSystemColorsEnabled(),
            ..Default::default()
        }
        .with_physical_safe_area([edges.top, edges.right, edges.bottom, edges.left]);
        metrics.safe_area.bottom = metrics
            .safe_area
            .bottom
            .max(surface.native.keyboard_inset());
        if surface.metrics != Some(metrics) {
            self.source
                .dispatch(&mut self.text, UiEvent::WindowMetrics(metrics));
            surface.metrics = Some(metrics);
        }
        if let Err(error) = self.source.render_logical_frame(
            &mut self.scene,
            &mut self.text,
            (logical.width, logical.height),
            scale,
        ) {
            eprintln!("iOS frame construction failed: {error}");
            return;
        }
        surface.native.sync(self.source.ime_state());
        if let Some(snapshot) = self.source.semantic_snapshot() {
            surface
                .native
                .elements
                .sync(&surface.native.view, &snapshot);
        }
        window.pre_present_notify();
        match surface.gpu.present(&self.scene, self.source.base_color()) {
            Err(error) => eprintln!("iOS presentation failed: {error}"),
            Ok(false) => window.request_redraw(),
            Ok(true) => {}
        }
    }
}

fn end_contact(mut contact: PointerEvent, phase: PointerPhase) -> UiEvent {
    contact.phase = phase;
    contact.buttons = 0;
    contact.button = None;
    UiEvent::Pointer(contact)
}

impl<V: TreeView> ApplicationHandler for Host<V> {
    fn can_create_surfaces(&mut self, events: &dyn ActiveEventLoop) {
        if self.surface.is_some() {
            return;
        }
        let window: Arc<dyn Window> = events
            .create_window(WindowAttributes::default())
            .expect("UIKit window")
            .into();
        window.recognize_pinch_gesture(true);
        window.recognize_rotation_gesture(true);
        let native = Native::new(window.as_ref(), self.wake.clone());
        let gpu = WgpuWindow::new(window.clone(), false).expect("Metal surface");
        self.source.set_gpu_context(gpu.gpu_context());
        window.request_redraw();
        self.surface = Some(Surface {
            native,
            window,
            gpu,
            metrics: None,
        });
    }

    fn destroy_surfaces(&mut self, _: &dyn ActiveEventLoop) {
        self.cancel_touches();
        self.source.set_gpu_context(None);
        self.surface = None;
    }

    fn resumed(&mut self, _: &dyn ActiveEventLoop) {
        self.suspended = false;
        self.source
            .handle_event(UiEvent::AppLifecycle(AppLifecycleEvent::Resumed));
        if let Some(s) = &self.surface {
            s.window.request_redraw();
        }
    }

    fn suspended(&mut self, _: &dyn ActiveEventLoop) {
        self.suspended = true;
        self.cancel_touches();
        self.source
            .handle_event(UiEvent::AppLifecycle(AppLifecycleEvent::Suspended));
    }

    fn proxy_wake_up(&mut self, _: &dyn ActiveEventLoop) {
        let actions = self
            .surface
            .as_ref()
            .map(|s| s.native.drain())
            .unwrap_or_default();
        let changed = self.source.poll_async() || !actions.is_empty();
        for action in actions {
            match action {
                Action::RefreshMetrics => {}
                Action::Access(action) => {
                    self.source.handle_semantic_action(action);
                }
                Action::CommitBack => {
                    if self.source.prepare_for_event(&mut self.text).is_ok() {
                        self.source.system_back();
                    }
                }
                Action::Back(gesture) => {
                    self.source
                        .dispatch(&mut self.text, UiEvent::BackGesture(gesture));
                }
                Action::Edit(client, event)
                    if self
                        .source
                        .ime_state()
                        .is_some_and(|s| s.client_id == client) =>
                {
                    self.source.dispatch(&mut self.text, UiEvent::Ime(event));
                }
                Action::Key(client, key)
                    if self
                        .source
                        .ime_state()
                        .is_some_and(|s| s.client_id == client) =>
                {
                    for phase in [KeyPhase::Down, KeyPhase::Up] {
                        self.source.dispatch(
                            &mut self.text,
                            UiEvent::Key(KeyEvent::logical(phase, key, Default::default())),
                        );
                    }
                }
                _ => {}
            }
        }
        if changed && let Some(s) = &self.surface {
            s.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, events: &dyn ActiveEventLoop) {
        let mut flow = ControlFlow::Wait;
        let completed = effects::drain(&mut self.source);
        if !self.suspended
            && let Some(s) = &self.surface
        {
            if completed || self.source.has_anim() {
                s.window.request_redraw();
            } else if let Some(deadline) = self.source.animation_deadline() {
                if deadline <= Instant::now() {
                    s.window.request_redraw();
                } else {
                    flow = ControlFlow::WaitUntil(deadline);
                }
            }
        }
        events.set_control_flow(flow);
    }

    fn window_event(&mut self, el: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(s) = &mut self.surface else { return };
        if id != s.window.id() {
            return;
        }
        match event {
            WindowEvent::CloseRequested => return el.exit(),
            WindowEvent::SurfaceResized(size) => s.gpu.resize(size.width, size.height),
            WindowEvent::ScaleFactorChanged { .. } => {}
            WindowEvent::Focused(focus) => {
                if !focus {
                    self.cancel_touches();
                }
                self.source.dispatch(&mut self.text, UiEvent::Focus(focus));
            }
            WindowEvent::PointerButton {
                button: ButtonSource::Touch { finger_id, force },
                position,
                primary,
                ..
            }
            | WindowEvent::PointerMoved {
                source: PointerSource::Touch { finger_id, force },
                position,
                primary,
                ..
            } => {
                let phase = match event {
                    WindowEvent::PointerButton {
                        state: ElementState::Pressed,
                        ..
                    } => PointerPhase::Down,
                    WindowEvent::PointerButton { .. } => PointerPhase::Up,
                    _ => PointerPhase::Move,
                };
                let id = touch_id(finger_id.into_raw());
                let scale = s.window.scale_factor();
                let contact = PointerEvent {
                    phase,
                    position: Point {
                        x: position.x / scale,
                        y: position.y / scale,
                    },
                    button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
                    buttons: u32::from(phase != PointerPhase::Up),
                    modifiers: Default::default(),
                    properties: PointerProperties {
                        id,
                        primary,
                        pointer_type: PointerType::Touch,
                        pressure: force.map(|force| force.normalized(None)),
                        ..Default::default()
                    },
                };
                if phase == PointerPhase::Up {
                    self.touches.remove(&id);
                } else {
                    self.touches.insert(id, contact);
                }
                self.source
                    .dispatch(&mut self.text, UiEvent::Pointer(contact));
                // A lifted finger cannot keep a button hovered.
                if phase == PointerPhase::Up && primary {
                    self.source
                        .dispatch(&mut self.text, end_contact(contact, PointerPhase::Leave));
                }
            }
            WindowEvent::PointerLeft {
                kind: PointerKind::Touch(finger),
                ..
            } => {
                // UIKit sends Left without Up when the system cancels a gesture.
                let Some(contact) = self.touches.remove(&touch_id(finger.into_raw())) else {
                    return;
                };
                self.source
                    .dispatch(&mut self.text, end_contact(contact, PointerPhase::Cancel));
            }
            WindowEvent::PinchGesture { delta, phase, .. } => {
                self.source.dispatch(
                    &mut self.text,
                    UiEvent::Gesture(GestureEvent::Pinch {
                        position: None,
                        delta,
                        phase: gesture_phase(phase),
                    }),
                );
            }
            WindowEvent::RotationGesture { delta, phase, .. } => {
                self.source.dispatch(
                    &mut self.text,
                    UiEvent::Gesture(GestureEvent::Rotation {
                        position: None,
                        delta: delta.into(),
                        phase: gesture_phase(phase),
                    }),
                );
            }
            WindowEvent::RedrawRequested => return self.draw(),
            _ => return,
        }
        if let Some(s) = &self.surface {
            s.window.request_redraw();
        }
    }
}

fn touch_id(raw: usize) -> PointerId {
    PointerId {
        lo: raw as u32,
        hi: (raw as u64 >> 32) as u32,
    }
}

fn gesture_phase(phase: TouchPhase) -> GesturePhase {
    match phase {
        TouchPhase::Started => GesturePhase::Started,
        TouchPhase::Moved => GesturePhase::Changed,
        TouchPhase::Ended => GesturePhase::Ended,
        TouchPhase::Cancelled => GesturePhase::Cancelled,
    }
}
