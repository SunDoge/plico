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

use plico_renderer::{
    AppLifecycleEvent, FrameSource, Point, PointerButton, PointerEvent, PointerId, PointerPhase,
    PointerProperties, PointerType, Scene, TextContext, UiEvent, WindowMetrics,
};
use plico_tree::{TreeSource, TreeView};
use plico_wgpu::WgpuWindow;
use std::{collections::HashMap, sync::Arc, time::Instant};

mod application;
mod surface;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_ui_kit::UIView;
use plico_wgpu::SurfaceHost;
use surface::Window;

/// Start UIKit on the main thread. Supply an application-owned font for portable text.
pub fn run(view: impl TreeView + 'static, font: &[u8]) -> ! {
    let mut source = TreeSource::with_clock(view, plico::SystemClock::default());
    let wake = application::waker();
    source.set_wake_callback(wake.clone());
    source.set_semantics_enabled(true);
    let mut text = TextContext::new();
    text.load_font(font.to_vec());
    application::launch(Box::new(Host {
        surface: None,
        wake,
        source,
        text,
        scene: Scene::new(),
        touches: HashMap::new(),
        suspended: false,
    }))
}
struct Surface {
    native: Native,
    gpu: WgpuWindow,
    window: Arc<Window>,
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
        let edges = surface.native.view.safeAreaInsets();
        let mut metrics = WindowMetrics {
            physical_width: size.width,
            physical_height: size.height,
            logical_width: logical.width.round() as u32,
            logical_height: logical.height.round() as u32,
            scale_factor: scale,
            focused: !self.suspended,
            reduced_motion: UIAccessibilityIsReduceMotionEnabled(),
            reduced_transparency: UIAccessibilityIsReduceTransparencyEnabled(),
            high_contrast: UIAccessibilityDarkerSystemColorsEnabled(),
            ..Default::default()
        }
        .with_physical_safe_area(
            [edges.top, edges.right, edges.bottom, edges.left].map(|v| (v * scale).round() as u32),
        );
        metrics.safe_area.bottom = metrics
            .safe_area
            .bottom
            .max(surface.native.keyboard_inset());
        if surface.metrics != Some(metrics) {
            surface.gpu.resize(size.width, size.height);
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
            Ok(false) => (self.wake)(),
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

trait Driver {
    fn mount(&mut self, view: Retained<UIView>, mtm: MainThreadMarker);
    fn frame(&mut self, events: Vec<UiEvent>) -> Option<Instant>;
}
impl<V: TreeView> Driver for Host<V> {
    fn mount(&mut self, view: Retained<UIView>, mtm: MainThreadMarker) {
        let window = Arc::new(Window(dispatch2::MainThreadBound::new(view.clone(), mtm)));
        let native = Native::new(view, self.wake.clone());
        let mut gpu = WgpuWindow::from_host(window.clone(), false).expect("Metal surface");
        gpu.set_surface_wake(self.wake.clone());
        self.source.set_gpu_context(gpu.gpu_context());
        self.surface = Some(Surface {
            native,
            window,
            gpu,
            metrics: None,
        });
    }

    fn frame(&mut self, events: Vec<UiEvent>) -> Option<Instant> {
        for mut event in events {
            match &mut event {
                UiEvent::AppLifecycle(AppLifecycleEvent::Suspended) => {
                    self.cancel_touches();
                    self.suspended = true;
                }
                UiEvent::AppLifecycle(AppLifecycleEvent::Resumed) => self.suspended = false,
                UiEvent::AppLifecycle(AppLifecycleEvent::MemoryWarning) => {
                    self.text.clear_caches();
                    if let Some(s) = &mut self.surface {
                        s.gpu.trim_gpu_cache();
                    }
                }
                UiEvent::Pointer(contact) => {
                    let id = contact.properties.id;
                    contact.properties.primary = self
                        .touches
                        .get(&id)
                        .map_or(self.touches.is_empty(), |p| p.properties.primary);
                    if matches!(contact.phase, PointerPhase::Up | PointerPhase::Cancel) {
                        self.touches.remove(&id);
                    } else {
                        self.touches.insert(id, *contact);
                    }
                }
                _ => {}
            }
            self.source.dispatch(&mut self.text, event);
        }
        let actions = self
            .surface
            .as_ref()
            .map(|s| s.native.drain())
            .unwrap_or_default();
        self.source.poll_async();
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

        if self.suspended {
            return None;
        }
        self.draw();
        if effects::drain(&mut self.source) || self.source.has_anim() {
            Some(Instant::now())
        } else {
            self.source.animation_deadline()
        }
    }
}
fn touch_id(raw: usize) -> PointerId {
    PointerId {
        lo: raw as u32,
        hi: (raw as u64 >> 32) as u32,
    }
}
