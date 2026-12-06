//! Bridge from [`Tree`] + [`TreeView`] to `plico_renderer::FrameSource`,
//! enabling direct rendering through `plico-wgpu` and `plico-shell` (`plico_desktop::run_source`).

use plico_renderer::{
    EffectCompletion, EffectRequest, EventResponse, FrameSource, FrameSourceError, KeyEvent, Scene,
    SemanticSnapshot, TextContext, UiEvent, WakeCallback, layout::PlacedNode,
};
use std::sync::Arc;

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
            initialized: false,
            semantics_enabled: false,
            last_semantics: None,
        }
    }

    fn settle(&mut self) {
        self.tree.set_theme(self.view.theme());
        let view = &mut self.view;
        self.tree.declare(|ui| view.show(ui));
        let mut again = self.tree.needs_rebuild | self.view.commit_declaration();
        if again {
            let view = &mut self.view;
            self.tree.declare(|ui| view.show(ui));
            again = self.view.commit_declaration();
            let _ = again;
        }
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
        self.viewport = Size::new(width as f32, height as f32);
        if !self.initialized || self.tree.needs_rebuild {
            self.settle();
        }
        self.tree.layout(tcx, self.viewport);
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
        let start_build = std::time::Instant::now();
        self.viewport = Size::new(width as f32, height as f32);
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

    fn base_color(&self) -> peniko::Color {
        resolve_color(self.tree.theme(), Color::Surface)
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
            ..EventResponse::IGNORED
        }
    }
}
