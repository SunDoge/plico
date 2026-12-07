//! Bridge from [`Tree`] + [`TreeView`] to `plico_renderer::FrameSource`,
//! enabling direct rendering through `plico-wgpu` and `plico-shell` (`plico_desktop::run_source`).

use plico_renderer::{
    EffectCompletion, EffectRequest, EventResponse, FrameSource, FrameSourceError, ImeState,
    KeyEvent, Modifiers, Point as RendererPoint, PointerButton, PointerEvent, PointerPhase,
    PointerProperties, Scene, SemanticAction, SemanticSnapshot, TextContext, UiEvent, WakeCallback,
    layout::PlacedNode,
    platform::{EmbeddedViewFocus, EmbeddedViewPlacement},
};
use std::{ops::Range, sync::Arc, time::Duration};
use web_time::Instant;

use crate::{
    key::NodeId,
    style::{Color, Theme, resolve_color},
    tree::Tree,
    ui::Ui,
    widget::Size,
};

mod effects;
pub(crate) mod hosted;
mod theme;

/// Minimal application contract for `plico-tree` views.
pub trait TreeView {
    fn theme(&self) -> Theme {
        Theme::light()
    }

    fn show(&mut self, ui: &mut Ui<'_>);

    /// Duration of the window's circular reveal when its palette changes.
    fn theme_transition_duration(&self) -> Duration {
        Duration::ZERO
    }

    fn set_wake_callback(&mut self, _wake: WakeCallback) {}

    fn poll_updates(&mut self) -> bool {
        false
    }

    fn on_app_lifecycle(&mut self, _event: plico::AppLifecycleEvent) -> bool {
        false
    }

    /// Handle a key that reached the application, using its host clock timestamp.
    fn on_unhandled_key(&mut self, _key: &KeyEvent, _now: std::time::Duration) -> bool {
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
    effects: effects::Effects,
    viewport: Size,
    background: Option<peniko::Color>,
    theme_transition: Option<Box<plico_renderer::theme_transition::ThemeTransition>>,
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
            effects: effects::Effects::default(),
            viewport: Size::new(800., 600.),
            background: None,
            theme_transition: None,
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
        source.enable_theme_transition();
        let now = clock.now();
        source.last_clock_now = now;
        source.tree.set_time(crate::style::FrameTime {
            now,
            delta: std::time::Duration::ZERO,
        });
        source.clock = Some(Box::new(clock));
        source
    }

    /// Set the host backdrop independently from widget colors.
    pub fn with_background(mut self, background: peniko::Color) -> Self {
        self.background = Some(background);
        self
    }

    fn sync_clock_and_viewport(&mut self, viewport: Size) {
        if viewport != self.viewport {
            self.viewport = viewport;
            self.tree.set_viewport(viewport);
            self.tree.needs_rebuild = true;
        } else {
            self.tree.set_viewport(viewport);
        }
        if let Some(now) = self.clock.as_ref().map(|clock| clock.now()) {
            self.advance_clock(now);
        }
        if self.tree.animation_requested() {
            self.tree.needs_rebuild = true;
        }
    }

    fn advance_clock(&mut self, now: std::time::Duration) {
        if now != self.last_clock_now {
            let delta = now.saturating_sub(self.last_clock_now);
            self.last_clock_now = now;
            self.tree.set_time(crate::style::FrameTime { now, delta });
        }
        self.tree.needs_rebuild |= self.tree.rebuild_at().is_some_and(|due| now >= due);
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.tree.focused()
    }

    /// Whether the active focus target accepts committed text and IME input.
    pub fn has_focused_text_input(&self) -> bool {
        self.tree
            .inner
            .focused_widget()
            .and_then(|pod| pod.widget.as_deref())
            .is_some_and(crate::Widget::accepts_text_input)
    }

    /// Find the interactive node at a position in window-logical coordinates.
    pub fn hit_test(&self, point: plico_renderer::Point) -> Option<NodeId> {
        self.tree
            .inner
            .pointer_target(kurbo::Point::new(point.x, point.y))
    }

    /// Current selection of the focused widget, if it exposes clipboard text.
    pub fn selected_text(&self) -> Option<String> {
        self.tree
            .inner
            .focused_widget()
            .and_then(|pod| pod.widget.as_deref()?.selected_text())
            .or_else(|| self.tree.inner.selected_static_text())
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

    /// Update presentation visibility for retained media and other components.
    pub fn set_window_occluded(&mut self, occluded: bool) -> bool {
        if self.tree.inner.window_occluded == occluded {
            return false;
        }
        self.tree.inner.window_occluded = occluded;
        self.request_rebuild();
        true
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
        self.invalidate_due_hosted_frames();
        self.tree
            .paint_scene(scene, tcx, viewport, self.background.is_none());
        self.compose_theme_transition(scene, viewport, scale);
    }

    fn settle(&mut self) {
        if self.clock.is_some() && self.tree.inner.event_time > self.last_clock_now {
            self.advance_clock(self.tree.inner.event_time);
        }
        self.tree.set_theme(self.view.theme());
        let view = &mut self.view;
        self.tree.declare(|ui| view.show(ui));
        let again = self.tree.needs_rebuild | self.view.commit_declaration();
        if again {
            self.tree.set_theme(self.view.theme());
            let view = &mut self.view;
            self.tree.declare(|ui| view.show(ui));
            let _ = self.view.commit_declaration();
        }
        self.last_semantics = None;
        self.initialized = true;
    }

    fn edit_accessible_widget(
        &mut self,
        target: u64,
        edit: impl FnOnce(&mut dyn crate::Widget) -> crate::EventResult,
    ) -> bool {
        let Some(id) = NodeId::from_raw(target) else {
            return false;
        };
        if self.tree.inner.is_inert(id) || !self.tree.apply_widget_action(id, edit) {
            return false;
        }
        if self.tree.needs_rebuild {
            self.settle();
            // An earlier sibling may read the value before the widget applies the edit.
            self.settle();
        } else {
            self.last_semantics = None;
        }
        true
    }

    fn layout_view(&mut self, tcx: &mut TextContext) {
        let scrolled = self
            .tree
            .inner
            .advance_selection_scroll(self.tree.time().now);
        self.tree.layout(tcx, self.viewport);
        if self.tree.inner.layout_needs_rebuild | self.tree.refresh_visibility() {
            self.settle();
            self.tree.layout(tcx, self.viewport);
            self.tree.needs_rebuild |=
                self.tree.inner.layout_needs_rebuild | self.tree.refresh_visibility();
        }
        self.sync_hosted_geometry(tcx);
        if scrolled {
            self.tree.inner.retarget_selection_drag();
        }
    }

    /// Dispatch a synthetic event and immediately re-settle (for headless tests).
    pub fn dispatch(&mut self, tcx: &mut TextContext, event: UiEvent) -> EventResponse {
        let _ = self.prepare_for_input(tcx, &event);
        let resp = self.handle_event(event);
        if self.tree.needs_rebuild {
            self.settle();
            self.layout_view(tcx);
        }
        resp
    }
}

impl<V: TreeView> FrameSource for TreeSource<V> {
    fn set_multi_click_settings(&mut self, settings: plico_renderer::MultiClickSettings) {
        let settings = settings.normalized();
        self.tree.inner.multi_click_settings = settings;
        self.tree.inner.hosted.clicks = settings;
        self.tree.inner.install_host_services();
    }

    fn set_gpu_context(&mut self, context: Option<plico_renderer::source::GpuContext>) {
        self.tree.inner.hosted.gpu = context;
        self.tree.inner.install_host_services();
    }

    fn prepare_for_event(&mut self, tcx: &mut TextContext) -> Result<(), FrameSourceError> {
        if !self.initialized || self.tree.needs_rebuild {
            self.settle();
        }
        if self.tree.geometry_dirty() {
            self.layout_view(tcx);
        }
        if let Some(id) = self.tree.focused() {
            let dirty = self
                .tree
                .inner
                .pod_mut(id)
                .widget
                .as_deref_mut()
                .map_or_else(crate::DirtyFlags::empty, |widget| {
                    widget.prepare_for_event(tcx)
                });
            if !dirty.is_empty() {
                self.tree.inner.mark_dirty(id, dirty);
                self.tree.needs_paint = true;
            }
        }
        if self.semantics_enabled && self.last_semantics.is_none() {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        }
        Ok(())
    }

    fn prepare_for_input(
        &mut self,
        tcx: &mut TextContext,
        event: &UiEvent,
    ) -> Result<(), FrameSourceError> {
        self.prepare_for_event(tcx)?;
        if let UiEvent::Key(key) = event
            && let Some(id) = self.tree.focused()
            && let Some(widget) = self.tree.inner.pod_mut(id).widget.as_deref_mut()
        {
            widget.prepare_for_key_event(tcx, key);
        }
        Ok(())
    }

    fn build_frame(&mut self, tcx: &mut TextContext, width: u32, height: u32) -> Vec<PlacedNode> {
        self.sync_clock_and_viewport(Size::new(width as f32, height as f32));
        if !self.initialized || self.tree.needs_rebuild {
            self.settle();
        }
        self.layout_view(tcx);
        self.tree.inner.sync_embedded_views(self.viewport);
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
        self.render_logical_frame(scene, tcx, (width as f32, height as f32), scale)
    }

    fn render_logical_frame(
        &mut self,
        scene: &mut Scene,
        tcx: &mut TextContext,
        (width, height): (f32, f32),
        scale: f64,
    ) -> Result<(usize, f64, f64), FrameSourceError> {
        if ![width, height]
            .into_iter()
            .all(|size| size.is_finite() && size >= 0.)
        {
            return Err(FrameSourceError::new("invalid logical viewport dimensions"));
        }
        tcx.set_native_paragraph_scale(scale);
        self.tree.set_device_scale(scale);
        let start_build = Instant::now();
        self.sync_clock_and_viewport(Size::new(width, height));
        if !self.initialized || self.tree.needs_rebuild {
            self.settle();
        }
        self.layout_view(tcx);
        let build_ms = start_build.elapsed().as_secs_f64() * 1000.;

        let start_paint = Instant::now();
        self.invalidate_due_hosted_frames();
        self.tree
            .paint_scene(scene, tcx, self.viewport, self.background.is_none());
        self.compose_theme_transition(scene, self.viewport, scale);
        let paint_ms = start_paint.elapsed().as_secs_f64() * 1000.;

        if self.semantics_enabled {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        }

        let node_count = self.tree.inner.node_count();
        Ok((node_count, build_ms, paint_ms))
    }

    fn set_embedded_view_underlays(&mut self, views: &[plico::EmbeddedViewKey]) {
        if self.tree.inner.embedded_views.registered != views {
            if self.tree.inner.embedded_views.registered.is_empty() != views.is_empty()
                && let Some(transition) = &mut self.theme_transition
            {
                transition.reset_endpoints();
            }
            self.tree.inner.embedded_views.registered = views.to_vec();
            self.request_rebuild();
        }
    }

    fn set_embedded_view_tab_stops(&mut self, views: &[plico::EmbeddedViewKey]) {
        self.tree.inner.embedded_views.tab_stops = views.to_vec();
    }

    fn composited_embedded_views(&self) -> Vec<EmbeddedViewPlacement> {
        self.tree.inner.embedded_views.placements.clone()
    }

    fn embedded_view_placements(&self, _scale: f64) -> Vec<EmbeddedViewPlacement> {
        self.composited_embedded_views()
    }

    fn embedded_view_for_semantic_focus(&self, target: u64) -> Option<plico::EmbeddedViewKey> {
        let key = self
            .last_semantics
            .as_ref()?
            .embedded_view_for_focus(target)?;
        self.tree
            .inner
            .embedded_views
            .placements
            .iter()
            .any(|placement| placement.key == key && placement.interactive)
            .then_some(key)
    }

    fn set_semantics_enabled(&mut self, enabled: bool) {
        self.semantics_enabled = enabled;
        if enabled {
            self.last_semantics = Some(self.tree.build_semantic_snapshot());
        }
    }

    fn take_accessibility_announcements(&mut self) -> Vec<String> {
        std::mem::take(&mut self.tree.inner.announcements)
    }

    fn semantic_snapshot(&self) -> Option<Arc<SemanticSnapshot>> {
        self.last_semantics.clone()
    }

    fn pointer_target(
        &self,
        position: RendererPoint,
        button: PointerButton,
    ) -> Option<(u64, Option<u64>)> {
        let point = kurbo::Point::new(position.x, position.y);
        let hit = self.tree.inner.pointer_target(point);
        if button == PointerButton::Secondary
            && let Some(owner) = self.tree.inner.context_at(point)
        {
            let hit = hit
                .filter(|&id| self.tree.inner.contains_node(owner, id))
                .unwrap_or(owner);
            return Some((hit.raw(), Some(owner.raw())));
        }
        hit.map(|id| (id.raw(), None))
    }

    fn pointer_cursor(&self) -> plico::CursorStyle {
        self.tree.inner.pointer_cursor()
    }

    fn has_primary_pointer_capture(&self) -> bool {
        self.tree.inner.pressed.is_some()
    }

    fn handle_semantic_action(&mut self, action: SemanticAction) -> bool {
        if let Some(clock) = &self.clock {
            self.tree.inner.event_time = clock.now();
        }
        match action {
            SemanticAction::Click { target } => {
                let Some(id) = NodeId::from_raw(target) else {
                    return false;
                };
                if self.tree.inner.is_inert(id) {
                    return false;
                }
                let Some(pod) = self.tree.inner.get_pod(id) else {
                    return false;
                };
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
                let previous_tip = self.tree.inner.tooltips.shown_custom();
                self.tree.inner.tooltips.dismiss(id);
                self.tree.inner.refresh_tooltips();
                self.tree.needs_rebuild |= previous_tip != self.tree.inner.tooltips.shown_custom();
                let down = self.tree.inner.dispatch_to(id, &make(PointerPhase::Down));
                let up = self.tree.inner.dispatch_to(id, &make(PointerPhase::Up));
                if down.request_rebuild || up.request_rebuild {
                    self.settle();
                    self.settle();
                }
                down.handled || up.handled
            }
            SemanticAction::Focus { target } => {
                let Some(id) = NodeId::from_raw(target) else {
                    return false;
                };
                if self.tree.inner.is_inert(id) {
                    return false;
                }
                if let Some(anchor) = self.tree.inner.select_option_anchor(id) {
                    self.tree.inner.option_focus = Some(id);
                    self.tree.inner.focus_with_reveal(anchor);
                    self.settle();
                    self.settle();
                    return true;
                }
                let focusable = self
                    .tree
                    .inner
                    .get_pod(id)
                    .and_then(|pod| pod.widget.as_deref())
                    .is_some_and(crate::Widget::focusable);
                if !focusable {
                    return false;
                }
                let changed = self.tree.focused() != Some(id);
                self.tree.inner.focus_with_reveal(id);
                let previous_tip = self.tree.inner.tooltips.shown_custom();
                self.tree.inner.tooltips.semantic_focus();
                self.tree.inner.refresh_tooltips();
                self.tree.needs_rebuild |= previous_tip != self.tree.inner.tooltips.shown_custom();
                self.tree.needs_paint = true;
                if changed {
                    self.settle();
                }
                true
            }
            SemanticAction::SetExpanded { target, expanded } => {
                self.edit_accessible_widget(target, |widget| widget.set_expanded(expanded))
            }
            SemanticAction::SetNumericValue { target, value } => {
                self.edit_accessible_widget(target, |widget| widget.set_numeric_value(value))
            }
            SemanticAction::Increment { target } | SemanticAction::Decrement { target } => {
                let increase = matches!(action, SemanticAction::Increment { .. });
                self.edit_accessible_widget(target, |widget| widget.step_numeric_value(increase))
            }
            SemanticAction::SetTextSelection {
                target,
                revision,
                selection,
            } => self.edit_accessible_widget(target, |widget| {
                widget.set_text_selection(revision, selection)
            }),
            SemanticAction::ActivateTextLink {
                target,
                revision,
                start,
            } => self.edit_accessible_widget(target, |widget| {
                widget.activate_text_link(revision, start)
            }),
            SemanticAction::ReplaceText {
                target,
                range,
                text,
            } => self.edit_accessible_widget(target, |widget| widget.replace_text(range, &text)),
            _ => false,
        }
    }

    fn ime_state(&self) -> Option<ImeState> {
        let id = self.tree.focused()?;
        let pod = self.tree.inner.focused_widget()?;
        let widget = pod.widget.as_deref()?;
        let r = pod.world_rect;
        if let Some(state) = widget.ime_state() {
            return Some(ImeState {
                client_id: id.raw(),
                cursor_area: window_bounds(state.cursor_area, pod),
                surrounding_text: state.surrounding_text,
                surrounding_cursor: state.surrounding_cursor,
                surrounding_anchor: state.surrounding_anchor,
                selection_utf16: state.selection_utf16,
                selection_reversed: state.selection_reversed,
                marked_range_utf16: state.marked_range_utf16,
                purpose: state.purpose,
                multiline: state.multiline,
                completion: state.completion,
                spellcheck: state.spellcheck,
            });
        }
        let text = widget.ime_text()?;
        let utf16_len = text.encode_utf16().count();
        Some(ImeState {
            client_id: id.raw(),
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

    fn ime_text_for_range(&self, range: Range<usize>) -> Option<String> {
        self.ime_query_text(range).map(|result| result.value)
    }

    fn ime_bounds_for_range(&self, range: Range<usize>) -> Option<[f64; 4]> {
        self.ime_query_bounds(range).map(|result| result.value)
    }

    fn ime_query_text(&self, range: Range<usize>) -> Option<plico::ImeRangeResult<String>> {
        let widget = self.tree.inner.focused_widget()?.widget.as_deref()?;
        widget.ime_query_text(range.start.min(range.end)..range.start.max(range.end))
    }

    fn ime_query_bounds(&self, range: Range<usize>) -> Option<plico::ImeRangeResult<[f64; 4]>> {
        let pod = self.tree.inner.focused_widget()?;
        let result = pod
            .widget
            .as_deref()?
            .ime_query_bounds(range.start.min(range.end)..range.start.max(range.end))?;
        Some(plico::ImeRangeResult {
            value: window_bounds(result.value, pod),
            actual_range: result.actual_range,
        })
    }

    fn ime_character_index_for_point(&self, point: RendererPoint) -> Option<usize> {
        let pod = self.tree.inner.focused_widget()?;
        pod.widget.as_deref()?.ime_character_index_for_point({
            let local = pod.world_to_local(kurbo::Point::new(point.x, point.y));
            RendererPoint {
                x: local.x,
                y: local.y,
            }
        })
    }

    fn base_color(&self) -> peniko::Color {
        self.background
            .unwrap_or_else(|| resolve_color(self.tree.theme(), Color::Surface))
    }

    fn has_anim(&self) -> bool {
        (self.initialized && self.tree.needs_rebuild)
            || self.theme_transition_active()
            || (self.clock.is_some()
                && (self.tree.animation_requested()
                    || !self.tree.inner.presentation_motions.is_empty()
                    || self.tree.paint_frame_requested()
                    || self.tree.inner.selection_scroll_pending()))
    }

    fn animation_deadline(&self) -> Option<Instant> {
        let deadline = self
            .tree
            .rebuild_at()
            .into_iter()
            .chain(self.tree.paint_deadline())
            .chain(self.tree.inner.tooltips.deadline())
            .min()
            .and_then(|deadline| {
                let now = self.clock.as_ref()?.now();
                Instant::now().checked_add(deadline.saturating_sub(now))
            });
        deadline
            .into_iter()
            .chain(self.hosted_animation_deadline())
            .min()
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.tree.inner.rebuild_inbox.set_wake(wake.clone());
        self.tree.inner.hosted.wake = Some(wake.clone());
        self.tree.inner.install_host_services();
        self.view.set_wake_callback(wake);
    }

    fn poll_async(&mut self) -> bool {
        let rebuilt = self.tree.inner.rebuild_inbox.take() | self.view.poll_updates();
        self.tree.needs_rebuild |= rebuilt;
        rebuilt | self.poll_hosted()
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.drain_effect()
    }

    fn complete_effect(&mut self, completion: EffectCompletion) {
        self.finish_effect(completion);
    }

    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        self.update_theme_origin(&event);
        if let Some(clock) = &self.clock {
            self.tree.inner.event_time = clock.now();
        }
        if let UiEvent::WindowMetrics(metrics) = &event {
            let effects_changed = self.update_effect_window(metrics.window_key);
            let preferences = self
                .tree
                .set_display_preferences(metrics.display_preferences());
            let safe_area = self.tree.set_safe_area(metrics.safe_area);
            let visibility = self.set_window_occluded(metrics.occluded);
            if preferences || safe_area || effects_changed || visibility {
                return EventResponse {
                    handled: true,
                    request_redraw: true,
                    ..EventResponse::IGNORED
                };
            }
        }
        if let UiEvent::NativeDrag(event) = event {
            let response = match event {
                plico::NativeDragEvent::Finished { id, outcome } => {
                    let changed = self.tree.inner.finish_native_drag(id, outcome);
                    EventResponse {
                        handled: changed,
                        request_redraw: changed,
                        ..EventResponse::IGNORED
                    }
                }
                event => self.tree.inner.handle_native_drop(event),
            };
            if response.request_redraw {
                self.request_rebuild();
            }
            return response;
        }
        if !cfg!(target_arch = "wasm32")
            && self.tree.context_menu_request(&event).is_none()
            && let Some(response) = self.open_text_menu(&event)
        {
            return response;
        }
        if let UiEvent::Pointer(pointer) = &event
            && let Some(request) = self.tree.inner.start_native_drag(pointer)
        {
            // Native drag takes ownership of the press and may never return a pointer-up.
            self.tree.handle_event(&UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Cancel,
                ..*pointer
            }));
            self.request_rebuild();
            return EventResponse {
                handled: true,
                request_redraw: true,
                start_native_drag: Some(request),
                ..EventResponse::IGNORED
            };
        }
        let focused = self.tree.focused();
        let mut r = self.tree.handle_event(&event);
        r.request_rebuild |= focused != self.tree.focused();
        if let UiEvent::AppLifecycle(event) = &event
            && self.view.on_app_lifecycle(*event)
        {
            r.handled = true;
            r.request_rebuild = true;
            r.request_paint = true;
        }

        if !r.handled
            && let UiEvent::Key(ref key) = event
            && self.view.on_unhandled_key(key, self.tree.inner.event_time)
        {
            r.handled = true;
            r.request_rebuild = true;
            r.request_paint = true;
        }
        // A wheel event can change the virtual window on every row boundary.
        // The next frame or prepare_for_event will declare it before hit testing.
        if r.request_rebuild && !matches!(event, UiEvent::Wheel(_)) {
            self.settle();
            self.settle();
        }
        let tab_direction = match &event {
            UiEvent::Key(key)
                if key.phase == plico_renderer::KeyPhase::Down && key.key == "Tab" =>
            {
                Some(key.modifiers.shift())
            }
            UiEvent::EmbeddedViewTabExit(exit) => Some(exit.backwards),
            _ => None,
        };
        let embedded_view_focus = if r.handled {
            tab_direction.and_then(|backwards| {
                let view = self.tree.inner.web_view_widget(self.tree.focused()?)?;
                Some(EmbeddedViewFocus {
                    key: view.view,
                    backwards,
                })
            })
        } else {
            None
        };
        EventResponse {
            handled: r.handled,
            request_redraw: r.request_paint || r.request_rebuild || r.request_layout,
            consume_key_text: r.consume_key_text,
            text_input: Some(self.has_focused_text_input()),
            clipboard: r.clipboard,
            embedded_view_focus,
            ..EventResponse::IGNORED
        }
    }
}

fn window_bounds([x0, y0, x1, y1]: [f32; 4], pod: &crate::tree::WidgetPod) -> [f64; 4] {
    let first = pod.local_to_world(kurbo::Vec2::new(f64::from(x0), f64::from(y0)));
    let last = pod.local_to_world(kurbo::Vec2::new(f64::from(x1), f64::from(y1)));
    [first.x, first.y, last.x, last.y]
}
