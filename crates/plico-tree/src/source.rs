//! Bridge from [`Tree`] + [`TreeView`] to `plico_renderer::FrameSource`,
//! enabling direct rendering through `plico-wgpu` and `plico-shell` (`plico_desktop::run_source`).

use plico_renderer::{
    EffectCompletion, EffectRequest, EventResponse, FrameSource, FrameSourceError, ImeState,
    KeyEvent, Modifiers, Point as RendererPoint, PointerButton, PointerEvent, PointerPhase,
    PointerProperties, Scene, SemanticAction, SemanticSnapshot, TextContext, UiEvent, WakeCallback,
    layout::PlacedNode,
};
use std::sync::Arc;
use web_time::Instant;

use crate::{
    style::{Color, Theme, resolve_color},
    tree::Tree,
    ui::Ui,
    widget::Size,
};

/// Minimal application contract for `plico-tree` views.
pub trait TreeView {
    fn theme(&self) -> Theme {
        Theme::light()
    }

    fn show(&mut self, ui: &mut Ui<'_>);

    fn set_wake_callback(&mut self, _wake: WakeCallback) {}

    fn poll_updates(&mut self) -> bool {
        false
    }

    fn on_unhandled_key(&mut self, _key: &KeyEvent) -> bool {
        false
    }

    fn commit_declaration(&mut self) -> bool {
        false
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        None
    }

    fn complete_effect(&mut self, _completion: EffectCompletion) {}
}

/// [`FrameSource`] adapter driving a [`TreeView`] through [`Tree`] and `plico-wgpu`.
pub struct TreeSource<V: TreeView> {
    pub view: V,
    pub tree: Tree,
    viewport: Size,
    clock: Option<Box<dyn plico::Clock>>,
    last_clock_now: std::time::Duration,
    initialized: bool,
    semantics_enabled: bool,
    last_semantics: Option<Arc<SemanticSnapshot>>,
}

impl<V: TreeView> TreeSource<V> {
    pub fn new(view: V) -> Self {
        let mut tree = Tree::new();
        tree.set_theme(view.theme());
        Self {
            view,
            tree,
            viewport: Size::new(800., 600.),
            clock: None,
            last_clock_now: std::time::Duration::ZERO,
            initialized: false,
            semantics_enabled: false,
            last_semantics: None,
        }
    }

    /// Construct a `TreeSource` driven by an injected deterministic [`plico::Clock`].
    pub fn with_clock(view: V, clock: impl plico::Clock + 'static) -> Self {
        let mut source = Self::new(view);
        let now = clock.now();
        source.last_clock_now = now;
        source.tree.set_time(crate::style::FrameTime {
            now,
            delta: std::time::Duration::ZERO,
        });
        source.clock = Some(Box::new(clock));
        source
    }

    fn sync_clock_and_viewport(&mut self, viewport: Size) {
        if (viewport.width - self.viewport.width).abs() > 0.01
            || (viewport.height - self.viewport.height).abs() > 0.01
        {
            self.viewport = viewport;
            self.tree.set_viewport(viewport);
            self.tree.needs_rebuild = true;
        } else {
            self.tree.set_viewport(viewport);
        }
        if let Some(clock) = &self.clock {
            let now = clock.now();
            if now != self.last_clock_now {
                let delta = now.saturating_sub(self.last_clock_now);
                self.last_clock_now = now;
                self.tree.set_time(crate::style::FrameTime { now, delta });
                self.tree.needs_rebuild = true;
            }
        }
        if self.tree.animation_requested() {
            self.tree.needs_rebuild = true;
        }
    }

    pub fn focused(&self) -> Option<crate::key::NodeId> {
        self.tree.focused()
    }

    pub fn view(&self) -> &V {
        &self.view
    }

    pub fn view_mut(&mut self) -> &mut V {
        &mut self.view
    }

    pub fn update(&mut self, f: impl FnOnce(&mut V)) {
        f(&mut self.view);
        self.tree.needs_rebuild = true;
    }

    pub fn request_rebuild(&mut self) {
        self.tree.needs_rebuild = true;
    }

    pub fn semantics(&mut self) -> Arc<SemanticSnapshot> {
        if let Some(snapshot) = &self.last_semantics {
            return snapshot.clone();
        }
        let snapshot = self.tree.build_semantic_snapshot();
        self.last_semantics = Some(snapshot.clone());
        snapshot
    }

    pub fn paint_scene(
        &mut self,
        scene: &mut Scene,
        tcx: &mut TextContext,
        (width, height): (u32, u32),
        scale: f64,
    ) {
        tcx.set_native_paragraph_scale(scale);
        self.tree.set_device_scale(scale);
        let viewport = Size::new(width as f32, height as f32);
        self.tree.paint(scene, tcx, viewport);
    }

    fn settle(&mut self) {
        self.tree.set_theme(self.view.theme());
        let view = &mut self.view;
        self.tree.declare(|ui| view.show(ui));
        let again = self.tree.needs_rebuild | self.view.commit_declaration();
        if again {
            let view = &mut self.view;
            self.tree.declare(|ui| view.show(ui));
            let _ = self.view.commit_declaration();
        }
        self.last_semantics = None;
        self.initialized = true;
    }

    /// Dispatch a synthetic event and immediately re-settle (for headless tests).
    pub fn dispatch(&mut self, tcx: &mut TextContext, event: UiEvent) -> EventResponse {
        let _ = self.prepare_for_event(tcx);
        let resp = self.handle_event(event);
        if self.tree.needs_rebuild {
            self.settle();
            self.tree.layout(tcx, self.viewport);
        }
        resp
    }
}

impl<V: TreeView> FrameSource for TreeSource<V> {
    fn prepare_for_event(&mut self, tcx: &mut TextContext) -> Result<(), FrameSourceError> {
        if !self.initialized || self.tree.needs_rebuild {
            self.settle();
            self.tree.layout(tcx, self.viewport);
        }
        Ok(())
    }

    fn build_frame(&mut self, tcx: &mut TextContext, width: u32, height: u32) -> Vec<PlacedNode> {
        self.sync_clock_and_viewport(Size::new(width as f32, height as f32));
        if !self.initialized || self.tree.needs_rebuild {
            self.settle();
        }
        self.tree.layout(tcx, self.viewport);
        if self.semantics_enabled {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        } else {
            self.last_semantics = None;
        }
        Vec::new()
    }

    fn render_frame(
        &mut self,
        scene: &mut Scene,
        tcx: &mut TextContext,
        (width, height): (u32, u32),
        scale: f64,
    ) -> Result<(usize, f64, f64), FrameSourceError> {
        tcx.set_native_paragraph_scale(scale);
        self.tree.set_device_scale(scale);
        let start_build = std::time::Instant::now();
        self.sync_clock_and_viewport(Size::new(width as f32, height as f32));
        if !self.initialized || self.tree.needs_rebuild {
            self.settle();
        }
        self.tree.layout(tcx, self.viewport);
        if self.semantics_enabled {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        }
        let build_ms = start_build.elapsed().as_secs_f64() * 1000.;

        let start_paint = std::time::Instant::now();
        self.tree.paint(scene, tcx, self.viewport);
        let paint_ms = start_paint.elapsed().as_secs_f64() * 1000.;

        let node_count = self.tree.inner.pods.iter().filter(|p| p.is_some()).count();
        Ok((node_count, build_ms, paint_ms))
    }

    fn set_semantics_enabled(&mut self, enabled: bool) {
        self.semantics_enabled = enabled;
        if enabled {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        }
    }

    fn semantic_snapshot(&self) -> Option<Arc<SemanticSnapshot>> {
        self.last_semantics.clone()
    }

    fn handle_semantic_action(&mut self, action: SemanticAction) -> bool {
        match action {
            SemanticAction::Click { target } => {
                let Some(idx) = target.checked_sub(1).map(|v| v as usize) else {
                    return false;
                };
                let Some(pod) = self.tree.inner.pods.get(idx).and_then(Option::as_ref) else {
                    return false;
                };
                let id = crate::key::NodeId(idx);
                let center = pod.world_rect.center();
                let make = |phase| {
                    UiEvent::Pointer(PointerEvent {
                        phase,
                        position: RendererPoint {
                            x: center.x,
                            y: center.y,
                        },
                        button: Some(PointerButton::Primary),
                        buttons: if phase == PointerPhase::Down { 1 } else { 0 },
                        modifiers: Modifiers::empty(),
                        properties: PointerProperties::default(),
                    })
                };
                let down = self.tree.inner.dispatch_to(id, &make(PointerPhase::Down));
                let up = self.tree.inner.dispatch_to(id, &make(PointerPhase::Up));
                if down.request_rebuild || up.request_rebuild {
                    self.settle();
                    self.settle();
                }
                down.handled || up.handled
            }
            SemanticAction::Focus { target } => {
                let Some(idx) = target.checked_sub(1).map(|v| v as usize) else {
                    return false;
                };
                if self.tree.inner.pods.get(idx).is_some_and(Option::is_some) {
                    self.tree.inner.focused = Some(crate::key::NodeId(idx));
                    self.tree.needs_paint = true;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn ime_state(&self) -> Option<ImeState> {
        let id = self.tree.focused()?;
        let pod = self.tree.inner.pods.get(id.0)?.as_ref()?;
        let text = pod.widget.as_deref()?.ime_text()?;
        let r = pod.world_rect;
        let utf16_len = text.encode_utf16().count();
        Some(ImeState {
            client_id: (id.0 as u64) + 1,
            cursor_area: [r.x0, r.y0, r.x1, r.y1],
            surrounding_text: text.to_owned(),
            surrounding_cursor: text.len(),
            surrounding_anchor: text.len(),
            selection_utf16: utf16_len..utf16_len,
            selection_reversed: false,
            marked_range_utf16: None,
            purpose: plico_renderer::WidgetImePurpose::Normal,
            multiline: false,
            completion: false,
            spellcheck: false,
        })
    }

    fn base_color(&self) -> peniko::Color {
        resolve_color(self.tree.theme(), Color::Surface)
    }

    fn has_anim(&self) -> bool {
        self.clock.is_some() && self.tree.animation_requested()
    }

    fn animation_deadline(&self) -> Option<Instant> {
        let deadline = self.tree.rebuild_at()?;
        let now = self.clock.as_ref()?.now();
        Instant::now().checked_add(deadline.saturating_sub(now))
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.view.set_wake_callback(wake);
    }

    fn poll_async(&mut self) -> bool {
        if self.view.poll_updates() {
            self.tree.needs_rebuild = true;
            true
        } else {
            false
        }
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.view.take_effect()
    }

    fn complete_effect(&mut self, completion: EffectCompletion) {
        self.view.complete_effect(completion);
    }

    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        let mut r = self.tree.handle_event(&event);
        if !r.handled
            && let UiEvent::Key(ref key) = event
            && self.view.on_unhandled_key(key)
        {
            r.handled = true;
            r.request_rebuild = true;
            r.request_paint = true;
        }
        if r.request_rebuild {
            self.settle();
            self.settle();
        }
        EventResponse {
            handled: r.handled,
            request_redraw: r.request_paint || r.request_rebuild || r.request_layout,
            consume_key_text: r.consume_key_text,
            ..EventResponse::IGNORED
        }
    }
}
