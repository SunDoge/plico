//! Experimental single-window UIKit host backed by Metal.
#![cfg(target_os = "ios")]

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
    source.set_wake_callback(Arc::new(move || proxy.wake_up()));
    let mut text = TextContext::new();
    text.load_font(font.to_vec());
    events.run_app(Host {
        surface: None,
        source,
        text,
        scene: Scene::new(),
        touches: HashMap::new(),
        suspended: false,
    })
}

struct Surface {
    gpu: WgpuWindow,
    window: Arc<dyn Window>,
    metrics: Option<WindowMetrics>,
}

struct Host<V: TreeView> {
    surface: Option<Surface>,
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
        let metrics = WindowMetrics {
            physical_width: size.width,
            physical_height: size.height,
            logical_width: logical.width.round() as u32,
            logical_height: logical.height.round() as u32,
            scale_factor: scale,
            focused: window.has_focus(),
            ..Default::default()
        }
        .with_physical_safe_area([edges.top, edges.right, edges.bottom, edges.left]);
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
        let gpu = WgpuWindow::new(window.clone(), false).expect("Metal surface");
        self.source.set_gpu_context(Some(gpu.gpu_context()));
        window.request_redraw();
        self.surface = Some(Surface {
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
        if self.source.poll_async()
            && let Some(s) = &self.surface
        {
            s.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, events: &dyn ActiveEventLoop) {
        let mut flow = ControlFlow::Wait;
        if !self.suspended
            && let Some(s) = &self.surface
        {
            if self.source.has_anim() {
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
