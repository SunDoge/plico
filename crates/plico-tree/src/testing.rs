//! Deterministic headless test harness for `plico-tree` views.

use std::sync::Arc;
use std::time::Duration;

use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point as RendererPoint, PointerButton,
    PointerEvent, PointerPhase, PointerProperties, Scene, SemanticSnapshot, TextContext, UiEvent,
};

use crate::{
    source::{TreeSource, TreeView},
    style::FrameTime,
    widget::Size,
    widgets::{ButtonWidget, TextInputWidget, ToggleWidget},
};

/// Headless driver for deterministic `plico-tree` unit & integration tests.
pub struct TreeTester<V: TreeView> {
    pub source: TreeSource<V>,
    pub text: TextContext,
    pub scene: Scene,
    viewport: Size,
    now: Duration,
}

impl<V: TreeView> TreeTester<V> {
    pub fn new(view: V) -> Self {
        Self::with_viewport(view, Size::new(800., 600.))
    }

    pub fn with_viewport(view: V, viewport: Size) -> Self {
        let mut tester = Self {
            source: TreeSource::new(view),
            text: TextContext::new(),
            scene: Scene::new(),
            viewport,
            now: Duration::ZERO,
        };
        tester.source.set_semantics_enabled(true);
        tester.frame();
        tester
    }

    pub fn view(&self) -> &V {
        &self.source.view
    }

    pub fn view_mut(&mut self) -> &mut V {
        &mut self.source.view
    }

    pub fn advance(&mut self, delta: Duration) {
        self.now += delta;
        self.source.tree.set_time(FrameTime {
            now: self.now,
            delta,
        });
        self.frame();
    }

    pub fn frame(&mut self) {
        self.source
            .render_frame(
                &mut self.scene,
                &mut self.text,
                (self.viewport.width as u32, self.viewport.height as u32),
                1.,
            )
            .expect("TreeTester render_frame");
    }

    pub fn semantics(&self) -> Arc<SemanticSnapshot> {
        self.source
            .semantic_snapshot()
            .expect("TreeTester enables semantics")
    }

    pub fn click_point(&mut self, x: f32, y: f32) {
        let make = |phase| {
            UiEvent::Pointer(PointerEvent {
                phase,
                position: RendererPoint {
                    x: f64::from(x),
                    y: f64::from(y),
                },
                button: Some(PointerButton::Primary),
                buttons: if phase == PointerPhase::Down { 1 } else { 0 },
                modifiers: Modifiers::empty(),
                properties: PointerProperties::default(),
            })
        };
        self.source
            .dispatch(&mut self.text, make(PointerPhase::Down));
        self.source.dispatch(&mut self.text, make(PointerPhase::Up));
        self.frame();
    }

    pub fn click_button(&mut self, label: &str) {
        let id = self
            .source
            .tree
            .find_widget::<ButtonWidget>(|b| b.label == label)
            .unwrap_or_else(|| panic!("button `{label}` not found"));
        let rect = self.source.tree.rect_of(id);
        self.click_point(rect.center().x as f32, rect.center().y as f32);
    }

    pub fn click_toggle(&mut self, label: &str) {
        let id = self
            .source
            .tree
            .find_widget::<ToggleWidget>(|t| t.label == label)
            .unwrap_or_else(|| panic!("toggle `{label}` not found"));
        let rect = self.source.tree.rect_of(id);
        self.click_point(rect.center().x as f32, rect.center().y as f32);
    }

    pub fn focus_input(&mut self, label: &str) {
        let id = self
            .source
            .tree
            .find_widget::<TextInputWidget>(|t| t.label == label)
            .unwrap_or_else(|| panic!("text_input `{label}` not found"));
        let rect = self.source.tree.rect_of(id);
        self.click_point(rect.center().x as f32, rect.center().y as f32);
    }

    pub fn press_key(&mut self, key: &str) {
        self.source.dispatch(
            &mut self.text,
            UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, Modifiers::empty())),
        );
        self.frame();
    }

    pub fn type_text(&mut self, text: &str) {
        for ch in text.chars() {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            self.press_key(s);
        }
    }
}
