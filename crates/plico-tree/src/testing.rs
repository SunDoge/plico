//! Deterministic headless test harness for `plico-tree` views.

use std::sync::Arc;
use std::time::Duration;

use plico::{Clock, VirtualClock};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point as RendererPoint, PointerButton,
    PointerEvent, PointerPhase, PointerProperties, Scene, SemanticAction, SemanticNode,
    SemanticSnapshot, TextContext, UiEvent,
};

use plico_renderer::platform::accessibility::{LiveAnnouncements, LiveRegions};

use crate::{
    source::{TreeSource, TreeView},
    widget::Size,
    widgets::{ButtonWidget, TextInputWidget, ToggleWidget},
};

/// Headless driver for deterministic `plico-tree` unit & integration tests.
pub struct TreeTester<V: TreeView> {
    pub source: TreeSource<V>,
    pub text: TextContext,
    pub scene: Scene,
    viewport: Size,
    clock: VirtualClock,
    reader: Option<(LiveRegions, LiveAnnouncements)>,
}

impl<V: TreeView> TreeTester<V> {
    pub fn new(view: V) -> Self {
        Self::with_viewport(view, Size::new(800., 600.))
    }

    pub fn with_viewport(view: V, viewport: Size) -> Self {
        let clock = VirtualClock::default();
        let mut tester = Self {
            source: TreeSource::with_clock(view, clock.clone()),
            text: TextContext::new(),
            scene: Scene::new(),
            viewport,
            clock,
            reader: None,
        };
        tester.source.set_semantics_enabled(true);
        tester.frame();
        tester
    }

    pub fn view(&self) -> &V {
        self.source.view()
    }

    pub fn view_mut(&mut self) -> &mut V {
        self.source.view_mut()
    }

    /// Advance the host's virtual clock and render any scheduled or active frames.
    pub fn advance(&mut self, delta: Duration) {
        let target = self
            .clock
            .now()
            .checked_add(delta)
            .expect("TreeTester clock overflow");
        if !self.source.has_anim() {
            while let Some(due) = self.source.tree.rebuild_at() {
                if due > target {
                    break;
                }
                let step = due.saturating_sub(self.clock.now());
                if !step.is_zero() {
                    self.clock.advance(step).expect("TreeTester clock overflow");
                }
                self.frame();
                if self.source.has_anim() {
                    break;
                }
            }
            let remaining = target.saturating_sub(self.clock.now());
            if !remaining.is_zero() {
                self.clock
                    .advance(remaining)
                    .expect("TreeTester clock overflow");
            }
            if self.source.has_anim() || self.source.tree.rebuild_at().is_none() {
                self.frame();
            }
            return;
        }
        self.clock
            .advance(delta)
            .expect("TreeTester clock overflow");
        self.frame();
    }

    /// Whether the source requests another animation frame.
    pub fn frame_pending(&self) -> bool {
        self.source.has_anim()
    }

    /// Update the simulated safe-area insets and render a frame.
    pub fn set_safe_area(&mut self, insets: plico::Edges<f32>) {
        if self.source.tree.set_safe_area(insets) {
            self.source.tree.needs_rebuild = true;
            self.frame();
        }
    }

    /// Drive at most `max_frames` at a fixed interval. Returns whether motion settled.
    pub fn settle_for(&mut self, max_frames: usize, frame_interval: Duration) -> bool {
        for _ in 0..max_frames {
            if !self.frame_pending() {
                return true;
            }
            self.advance(frame_interval);
        }
        !self.frame_pending()
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        assert!(
            width > 0 && height > 0,
            "TreeTester viewport must be positive"
        );
        self.viewport = Size::new(width as f32, height as f32);
        self.frame();
    }

    /// Logical pixel dimensions of the test window.
    pub fn viewport_size(&self) -> (u32, u32) {
        (self.viewport.width as u32, self.viewport.height as u32)
    }

    pub fn frame(&mut self) {
        let size = self.viewport_size();
        self.source
            .render_frame(&mut self.scene, &mut self.text, size, 1.)
            .expect("TreeTester render_frame");
        let explicit = self.source.take_accessibility_announcements();
        if let Some((regions, pending)) = &mut self.reader {
            pending.polite.extend(explicit);
            let live = self
                .source
                .semantic_snapshot()
                .map_or_else(LiveAnnouncements::default, |snapshot| {
                    regions.update_shared(&snapshot)
                });
            pending.polite.extend(live.polite);
            pending.assertive.extend(live.assertive);
        }
    }

    /// Attach or detach a test screen reader using the latest snapshot as its baseline.
    pub fn set_accessibility_enabled(&mut self, enabled: bool) {
        if enabled && self.reader.is_none() {
            let mut regions = LiveRegions::default();
            regions.update_shared(&self.semantics());
            self.reader = Some((regions, LiveAnnouncements::default()));
        } else if !enabled {
            self.reader = None;
        }
    }

    pub fn take_accessibility_announcements(&mut self) -> Vec<String> {
        self.reader
            .as_mut()
            .map(|(_, pending)| std::mem::take(&mut pending.polite))
            .unwrap_or_default()
    }

    pub fn take_accessibility_alerts(&mut self) -> Vec<String> {
        self.reader
            .as_mut()
            .map(|(_, pending)| std::mem::take(&mut pending.assertive))
            .unwrap_or_default()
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
        let rect = self.source.tree.rect_of(id).expect("laid-out widget");
        self.click_point(rect.center().x as f32, rect.center().y as f32);
    }

    pub fn click_toggle(&mut self, label: &str) {
        let id = self
            .source
            .tree
            .find_widget::<ToggleWidget>(|t| t.label == label)
            .unwrap_or_else(|| panic!("toggle `{label}` not found"));
        let rect = self.source.tree.rect_of(id).expect("laid-out widget");
        self.click_point(rect.center().x as f32, rect.center().y as f32);
    }

    pub fn focus_input(&mut self, label: &str) {
        let id = self
            .source
            .tree
            .find_widget::<TextInputWidget>(|t| t.label == label)
            .unwrap_or_else(|| panic!("text_input `{label}` not found"));
        let rect = self.source.tree.rect_of(id).expect("laid-out widget");
        self.click_point(rect.center().x as f32, rect.center().y as f32);
    }

    pub fn find(&self, label: &str) -> Option<SemanticNode> {
        self.semantics()
            .exposed_nodes()
            .into_iter()
            .find(|n| n.label.as_deref() == Some(label))
            .cloned()
    }

    /// Returns the layout rectangle of a retained text widget, including decorative labels.
    pub fn text_bounds(&self, label: &str) -> Option<kurbo::Rect> {
        let tree = &self.source.tree;
        let id = tree.find_widget::<crate::widgets::TextWidget>(|text| text.content == label)?;
        (!tree.inner.is_inert(id))
            .then(|| tree.rect_of(id))
            .flatten()
    }

    pub fn has_text(&self, label: &str) -> bool {
        self.find(label).is_some()
    }

    pub fn click(&mut self, label: &str) {
        let snap = self.semantics();
        let node = snap
            .exposed_nodes()
            .into_iter()
            .find(|n| {
                n.label.as_deref() == Some(label)
                    && matches!(
                        n.role,
                        plico_renderer::SemanticRole::Button
                            | plico_renderer::SemanticRole::CheckBox
                            | plico_renderer::SemanticRole::Switch
                            | plico_renderer::SemanticRole::TextInput
                    )
            })
            .or_else(|| {
                snap.exposed_nodes()
                    .into_iter()
                    .find(|n| n.label.as_deref() == Some(label))
            })
            .cloned()
            .unwrap_or_else(|| panic!("node `{label}` not found"));
        assert!(
            self.source
                .handle_semantic_action(SemanticAction::Click { target: node.id }),
            "semantic click on `{label}` was not handled"
        );
        self.frame();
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
