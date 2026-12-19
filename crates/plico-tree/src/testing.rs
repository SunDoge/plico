//! Deterministic headless test harness for `plico-tree` views.

use std::sync::Arc;
use std::time::Duration;

use plico::{Clock, VirtualClock};
use plico_renderer::{
    FrameSource, Modifiers, Point as RendererPoint, Scene, SemanticAction, SemanticNode,
    SemanticRole, SemanticSnapshot, TextContext, UiEvent,
};

use plico_renderer::platform::accessibility::{LiveAnnouncements, LiveRegions};

use crate::{
    source::{TreeSource, TreeView},
    widget::Size,
    widgets::{ButtonWidget, TextInputWidget, ToggleWidget},
};

/// A stateless test scene. A function pointer lets unrelated fixtures share
/// the same TreeSource and TreeTester instantiations without boxing the view.
#[derive(Clone, Copy)]
pub struct TestView(pub fn(&mut crate::Ui<'_>));

impl TreeView for TestView {
    fn show(&mut self, ui: &mut crate::Ui<'_>) {
        (self.0)(ui);
    }
}

/// An observation made at one exact virtual-clock instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrajectorySample<T> {
    pub at: Duration,
    pub value: T,
}

impl<const N: usize> TrajectorySample<[f64; N]> {
    /// Average velocity per second up to a later sample, on each observed axis.
    pub fn velocity_to(&self, next: &Self) -> Option<[f64; N]> {
        let seconds = next.at.checked_sub(self.at)?.as_secs_f64();
        (seconds > 0.).then(|| std::array::from_fn(|i| (next.value[i] - self.value[i]) / seconds))
    }
}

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
        Self::with_clock(view, viewport, VirtualClock::default())
    }

    /// Mount with a shared clock so tests can advance time before dispatching input.
    pub fn with_clock(view: V, viewport: Size, clock: VirtualClock) -> Self {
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

    /// Observe an animation at increasing offsets relative to the current
    /// virtual time. An initial zero captures the already presented frame.
    /// Observations can include geometry, state, or paint commands.
    pub fn trace_motion<T>(
        &mut self,
        offsets: &[Duration],
        mut observe: impl FnMut(&Self) -> T,
    ) -> Vec<TrajectorySample<T>> {
        assert!(
            offsets.windows(2).all(|pair| pair[0] < pair[1]),
            "motion offsets must be strictly increasing"
        );
        let mut previous = Duration::ZERO;
        offsets
            .iter()
            .map(|&offset| {
                if offset > previous {
                    self.advance(offset - previous);
                }
                previous = offset;
                TrajectorySample {
                    at: self.clock.now(),
                    value: observe(self),
                }
            })
            .collect()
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

    /// Snapshot of the unique exposed node matching this role and label.
    #[track_caller]
    pub fn node(&self, role: SemanticRole, label: &str) -> SemanticNode {
        self.semantics().expect_node(role, label).clone()
    }

    /// Activate a uniquely named control through accessibility, without pointer hit testing.
    #[track_caller]
    pub fn activate(&mut self, role: SemanticRole, label: &str) {
        self.perform_action(SemanticAction::Click {
            target: self.node_id(role, label),
        });
    }

    /// Set a uniquely named slider through the same accessibility path.
    #[track_caller]
    pub fn set_slider_value(&mut self, label: &str, value: f64) {
        self.perform_action(SemanticAction::SetNumericValue {
            target: self.node_id(SemanticRole::Slider, label),
            value,
        });
    }

    /// ID of the unique exposed node matching this role and label.
    #[track_caller]
    pub fn node_id(&self, role: SemanticRole, label: &str) -> u64 {
        self.semantics().expect_node(role, label).id
    }

    /// Logical bounds of the unique exposed node matching this role and label.
    #[track_caller]
    pub fn node_bounds(&self, role: SemanticRole, label: &str) -> [f32; 4] {
        self.semantics().expect_node(role, label).bounds
    }

    /// Move an unpressed pointer without clicking or changing keyboard focus.
    pub fn move_pointer(&mut self, x: f32, y: f32) {
        self.dispatch_event(UiEvent::mouse_move(RendererPoint {
            x: f64::from(x),
            y: f64::from(y),
        }));
    }

    pub fn click_point(&mut self, x: f32, y: f32) {
        for event in UiEvent::click(RendererPoint {
            x: f64::from(x),
            y: f64::from(y),
        }) {
            self.source.dispatch(&mut self.text, event);
        }
        self.frame();
    }

    fn click_widget(&mut self, id: Option<crate::NodeId>, kind: &str, label: &str) {
        let id = id.unwrap_or_else(|| panic!("{kind} `{label}` not found"));
        let center = self
            .source
            .tree
            .rect_of(id)
            .expect("laid-out widget")
            .center();
        self.click_point(center.x as f32, center.y as f32);
    }

    pub fn click_button(&mut self, label: &str) {
        let id = self
            .source
            .tree
            .find_widget::<ButtonWidget>(|b| b.label == label);
        self.click_widget(id, "button", label);
    }

    pub fn click_toggle(&mut self, label: &str) {
        let id = self
            .source
            .tree
            .find_widget::<ToggleWidget>(|t| t.label == label);
        self.click_widget(id, "toggle", label);
    }

    pub fn focus_input(&mut self, label: &str) {
        let id = self
            .source
            .tree
            .find_widget::<TextInputWidget>(|t| t.label == label);
        self.click_widget(id, "text_input", label);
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

    /// Returns each scrollport, offset, and maximum offset along an axis, in tree order.
    pub fn scroll_viewports(
        &self,
        axis: crate::widgets::ScrollAxis,
    ) -> Vec<(kurbo::Rect, f32, f32)> {
        let tree = &self.source.tree.inner;
        let mut nodes = vec![tree.root];
        let mut viewports = Vec::new();
        while let Some(id) = nodes.pop() {
            let Some(pod) = tree.get_pod(id) else {
                continue;
            };
            if let Some(scroll) = pod
                .widget
                .as_deref()
                .and_then(|widget| {
                    widget
                        .as_any()
                        .downcast_ref::<crate::widgets::ScrollWidget>()
                })
                .and_then(|scroll| scroll.position(axis))
            {
                viewports.push((pod.world_rect, scroll.offset, scroll.range()));
            }
            nodes.extend(pod.children.iter().rev().map(|&(_, child)| child));
        }
        viewports
    }

    /// Returns offsets of scroll containers along an axis, in tree order.
    pub fn scroll_offsets(&self, axis: crate::widgets::ScrollAxis) -> Vec<f32> {
        self.scroll_viewports(axis)
            .into_iter()
            .map(|(_, offset, _)| offset)
            .collect()
    }

    /// Returns a UTF-8 caret rectangle from the paragraph's actual shaped layout.
    pub fn text_caret(&self, label: &str, byte: usize) -> Option<kurbo::Rect> {
        let (pod, layout) = self.shaped_text(label)?;
        Some(text_world_rect(pod, layout.caret_rect(byte)?))
    }

    /// Returns the shaped fragments spanned by a UTF-8 range.
    pub fn text_fragments(
        &self,
        label: &str,
        range: std::ops::Range<usize>,
    ) -> Option<Vec<kurbo::Rect>> {
        let (pod, layout) = self.shaped_text(label)?;
        Some(
            layout
                .selection_rects(range)
                .into_iter()
                .map(|bounds| text_world_rect(pod, bounds))
                .collect(),
        )
    }

    fn shaped_text(
        &self,
        label: &str,
    ) -> Option<(
        &crate::tree::WidgetPod,
        plico_renderer::paragraph::ParagraphLayout,
    )> {
        let tree = &self.source.tree;
        let id = tree.find_widget::<crate::widgets::TextWidget>(|text| text.content == label)?;
        let pod = tree.inner.get_pod(id)?;
        let text = pod
            .widget
            .as_deref()?
            .as_any()
            .downcast_ref::<crate::widgets::TextWidget>()?;
        Some((pod, text.selection_layout()?))
    }

    pub fn has_text(&self, label: &str) -> bool {
        self.find(label).is_some()
    }

    pub fn click(&mut self, label: &str) {
        let snap = self.semantics();
        let mut matches = snap
            .exposed_nodes()
            .into_iter()
            .filter(|node| node.label.as_deref() == Some(label));
        let first = matches
            .next()
            .unwrap_or_else(|| panic!("node `{label}` not found"));
        let node = std::iter::once(first)
            .chain(matches)
            .find(|node| {
                matches!(
                    node.role,
                    SemanticRole::Button
                        | SemanticRole::CheckBox
                        | SemanticRole::Switch
                        | SemanticRole::TextInput
                )
            })
            .unwrap_or(first);
        assert!(
            self.source
                .handle_semantic_action(SemanticAction::Click { target: node.id }),
            "semantic click on `{label}` was not handled"
        );
        self.frame();
    }

    /// Prepare layout for input, dispatch through the tree and render one frame.
    /// Use [`Self::send_event`] for tests of raw host event handling.
    pub fn dispatch_event(&mut self, event: UiEvent) -> plico_renderer::EventResponse {
        let response = self.source.dispatch(&mut self.text, event);
        self.frame();
        response
    }

    /// Deliver one raw host event and render its resulting frame.
    pub fn send_event(&mut self, event: UiEvent) -> plico_renderer::EventResponse {
        let response = self.source.handle_event(event);
        self.frame();
        response
    }

    /// Require an assistive action to be handled, then render one frame.
    #[track_caller]
    pub fn perform_action(&mut self, action: SemanticAction) {
        assert!(
            self.source.handle_semantic_action(action),
            "unhandled semantic action"
        );
        self.frame();
    }

    /// Change only the motion preference and render one frame at the current time.
    pub fn set_reduced_motion(&mut self, reduce_motion: bool) {
        self.source
            .tree
            .set_display_preferences(plico::DisplayPreferences {
                reduce_motion,
                ..self.source.tree.inner.display_preferences
            });
        self.frame();
    }

    pub fn press_key(&mut self, key: &str) {
        self.dispatch_event(UiEvent::key_down(key, Modifiers::empty()));
    }

    pub fn type_text(&mut self, text: &str) {
        for ch in text.chars() {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            self.press_key(s);
        }
    }
}

fn text_world_rect(
    pod: &crate::tree::WidgetPod,
    [left, top, right, bottom]: [f32; 4],
) -> kurbo::Rect {
    let top_left = pod.local_to_world(kurbo::Vec2::new(left.into(), top.into()));
    let bottom_right = pod.local_to_world(kurbo::Vec2::new(right.into(), bottom.into()));
    kurbo::Rect::from_points(top_left, bottom_right)
}

mod motion;
pub use motion::{MotionBudget, MotionCost};
