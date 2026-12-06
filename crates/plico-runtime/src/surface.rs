//! Host-owned native content in one explicitly sized Plico layout slot.
//! The widget is never serialized into a UI checkpoint.
use super::{HostView, Source};
use plico::Engine;
use plico_renderer::platform::effect::{EffectId, EffectPayload, EffectScope};
use plico_renderer::{
    EffectCompletion, EffectRequest, EventResponse, FrameSource, FrameStats, ImeState,
    MeasureContext, PaintContext, Point, PointerPhase, Scene, TextContext, UiEvent, WakeCallback,
    Widget, WidgetAvailableSpace, WidgetChanges, WidgetGeometry, WidgetNodeEvent,
    layout::PlacedNode, scene::SceneParts,
};
use std::{collections::HashMap, sync::Arc, time::Instant};

enum EffectOrigin {
    View(EffectId),
    Widget(EffectId),
}

pub(super) struct HostedRenderCache {
    revision: u64,
    backend_commits: usize,
    text_generation: usize,
    nodes: Vec<PlacedNode>,
    retain_scene: bool,
    parts: SceneParts,
    dirty_paint: Vec<taffy::NodeId>,
}

impl HostedRenderCache {
    fn new(source: &mut Source<impl HostView>, text: &TextContext) -> Self {
        let nodes = source.adapter.presented();
        let mut parts = SceneParts::default();
        let retain_scene = nodes.len() >= 128;
        if retain_scene {
            let scrollports: Vec<_> = nodes
                .iter()
                .filter(|node| Self::movable_scrollport(node))
                .map(|node| node.node_id)
                .collect();
            let ancestors = scrollports.iter().flat_map(|&port| {
                source
                    .adapter
                    .placed_ancestors(port)
                    .map(|node| node.node_id)
            });
            // Keep the scrollports and their enclosing clips in the main
            // command stream so the single-port hint keeps its paint order.
            parts.set_scroll_roots(&scrollports, ancestors);
        }
        Self {
            revision: source.paint_revision(),
            backend_commits: source.batch_stats().backend_commits,
            text_generation: text.cache_generation(),
            nodes,
            retain_scene,
            parts,
            dirty_paint: Vec::new(),
        }
    }

    fn movable_scrollport(node: &PlacedNode) -> bool {
        node.scroll.scrollable.contains(&true) && node.scroll.range.iter().any(|&range| range > 0.)
    }

    fn refresh_placements(&mut self, source: &mut Source<impl HostView>) -> bool {
        self.dirty_paint.clear();
        let revision = source.paint_revision();
        if self.revision == revision {
            return true;
        }
        let commits = source.batch_stats().backend_commits;
        let adapter = &mut source.adapter;
        let stats = adapter.stats;
        let ranges = &adapter.scene_scroll_ranges;
        // Consume only the latest update. A skipped commit could have changed
        // a sibling or inserted a tooltip.
        if !self.retain_scene
            || self.revision.checked_add(1) != Some(revision)
            || self.backend_commits.checked_add(1) != Some(commits)
            || adapter.scene_full_dirty
            || stats.layout_runs != 0
            || stats.created != 0
            || stats.removed != 0
            || stats.flatten_visits != ranges.iter().map(std::ops::Range::len).sum::<usize>()
            || !adapter.shared_matches.flights.is_empty()
            || self.nodes.len() != adapter.placed.len()
            || !adapter.tips.layer().is_empty()
        {
            return false;
        }
        if !adapter
            .scene_scroll_roots
            .iter()
            .all(|&root| self.parts.contains_scroll_root(root))
        {
            return false;
        }
        for id in &adapter.scene_dirty_nodes {
            let Some(&index) = adapter.placed_indices.get(id) else {
                return false;
            };
            if ranges.iter().any(|range| range.contains(&index)) {
                continue;
            }
            let previous = &self.nodes[index];
            let next = &adapter.placed[index];
            // Outside the projected ranges, only allow paint updates that
            // leave placement and the renderer's grouping intact.
            if stats.presentation_visits != stats.flatten_visits
                || stats.changes.contains(plico::Changes::TRANSFORM)
                || Self::movable_scrollport(previous) != Self::movable_scrollport(next)
                || previous.paint.flags.joined_edge().is_some()
                    != next.paint.flags.joined_edge().is_some()
            {
                return false;
            }
            self.dirty_paint.push(*id);
        }
        if ranges.is_empty() && self.dirty_paint.is_empty() {
            return false;
        }
        for range in ranges {
            self.nodes[range.clone()].clone_from_slice(&adapter.placed[range.clone()]);
            adapter.stats.placed_node_clones += range.len();
        }
        for id in &self.dirty_paint {
            let index = adapter.placed_indices[id];
            self.nodes[index].clone_from(&adapter.placed[index]);
            adapter.stats.placed_node_clones += 1;
        }
        self.revision = revision;
        true
    }
}

/// A single native widget anchored to a unique static local layout key.
///
/// The slot must have a size supplied by layout. Intrinsic measurement is not
/// fed back to Taffy. Native content is inserted at its node's paint position.
pub struct SurfaceSource<V: HostView, W: Widget> {
    pub source: Source<V>,
    pub widget: W,
    slot: &'static str,
    node: Option<taffy::NodeId>,
    rect: [f32; 4],
    local_to_window: [f64; 6],
    window_to_local: [f64; 6],
    focused: bool,
    window_focused: bool,
    captured: bool,
    visible: bool,
    mounted: bool,
    event_dirty: bool,
    layout_pending: bool,
    entity: Option<plico::Entity>,
    scale: f64,
    pending_effects: HashMap<EffectId, EffectOrigin>,
    next_effect: u32,
    on_event: Option<fn(&mut V, WidgetNodeEvent) -> bool>,
}
impl<V: HostView, W: Widget> SurfaceSource<V, W> {
    pub fn new(view: V, widget: W, slot: &'static str) -> Self {
        Self::with_clock(view, widget, slot, plico::SystemClock::default())
    }
    pub fn with_clock(
        view: V,
        widget: W,
        slot: &'static str,
        clock: impl plico::Clock + 'static,
    ) -> Self {
        let mut source = Source::with_clock(view, clock);
        if widget.has_text_edit_menu() {
            source.engine.set_text_edit_menu_slot(slot.into());
        }
        Self {
            source,
            widget,
            slot,
            node: None,
            rect: [0.; 4],
            local_to_window: [1., 0., 0., 1., 0., 0.],
            window_to_local: [1., 0., 0., 1., 0., 0.],
            focused: false,
            window_focused: true,
            captured: false,
            visible: false,
            mounted: false,
            event_dirty: false,
            layout_pending: false,
            entity: None,
            scale: 1.,
            pending_effects: HashMap::new(),
            next_effect: 0,
            on_event: None,
        }
    }
    /// Current native slot origin and size in window-logical coordinates.
    pub fn viewport_rect(&self) -> Option<[f32; 4]> {
        self.visible.then_some(self.rect)
    }
    pub fn with_events(mut self, handler: fn(&mut V, WidgetNodeEvent) -> bool) -> Self {
        self.on_event = Some(handler);
        self
    }
    fn locate(engine: &Engine, parent: plico::Entity, key: &'static str) -> Option<plico::Entity> {
        let node = engine.node(parent)?;
        if node.style.layout.display == plico::Display::None {
            return None;
        }
        engine
            .find(parent, key)
            .filter(|&entity| {
                engine
                    .node(entity)
                    .is_some_and(|n| n.style.layout.display != plico::Display::None)
            })
            .or_else(|| {
                node.children
                    .iter()
                    .find_map(|child| Self::locate(engine, *child, key))
            })
    }
    fn layout_surface(&mut self, text: &mut TextContext, nodes: &[PlacedNode]) {
        self.layout_pending = false;
        self.widget.set_frame_time(self.source.engine.time());
        self.entity = Self::locate(&self.source.engine, self.source.engine.root(), self.slot);
        if let Some(entity) = self.entity
            && let Some(labels) = self.source.engine.text_edit_menu_labels(entity)
        {
            let rtl = self
                .source
                .engine
                .node(entity)
                .is_some_and(|node| node.style.layout.direction == plico::Direction::Rtl);
            self.widget.set_text_edit_menu(labels, rtl);
        }
        self.node = self.entity.and_then(|e| self.source.adapter.backend_id(e));
        let slot = self
            .node
            .and_then(|id| nodes.iter().find(|n| n.node_id == id));
        if let Some(slot) = slot {
            let [w, h] = slot.content_size;
            let visible = w > 0. && h > 0.;
            if visible != self.visible {
                self.widget.visibility_changed(visible);
                if visible && !self.mounted {
                    self.widget.mounted();
                    self.mounted = true;
                }
                self.visible = visible;
            }
            // This first embedding API supports ordinary layout slots;
            // transformed native surfaces need a separate geometry contract.
            let origin = slot.content_origin;
            self.rect = [origin[0], origin[1], w, h];
            self.local_to_window = [1., 0., 0., 1., origin[0] as f64, origin[1] as f64];
            self.window_to_local = [1., 0., 0., 1., -origin[0] as f64, -origin[1] as f64];
            let mut measure = MeasureContext::new(
                [Some(w), Some(h)],
                [
                    WidgetAvailableSpace::Definite(w),
                    WidgetAvailableSpace::Definite(h),
                ],
                self.scale,
                text,
            );
            self.widget.measure(&mut measure);
            self.widget.layout_changed(WidgetGeometry {
                content_size: [w, h],
                device_scale: self.scale,
                local_to_window: self.local_to_window,
                window_to_local: self.window_to_local,
            });
            if visible
                && self
                    .widget
                    .layout_feedback(text)
                    .contains(WidgetChanges::LAYOUT)
            {
                self.source.request_rebuild();
                self.layout_pending = true;
            }
            // Actual device scale is supplied by paint_scene, below.
        } else {
            if self.visible {
                self.widget.visibility_changed(false);
            }
            self.visible = false;
            self.focus(false);
            self.captured = false;
        }
        let target = self.entity.filter(|&entity| {
            self.visible
                && self.widget.accepts_focus()
                && self.widget.accepts_input()
                && self
                    .source
                    .engine
                    .node(entity)
                    .is_some_and(|node| !node.style.disabled)
        });
        self.source
            .adapter
            .set_hosted_focus_target(&mut self.source.engine, target);
        if self.widget.accepts_focus() {
            self.sync_hosted_focus();
        }
    }

    fn paint_surface(
        &mut self,
        scene: &mut Scene,
        nodes: &mut [PlacedNode],
        text: &mut TextContext,
        size: (u32, u32),
        scale: f64,
        mut parts: Option<(&mut SceneParts, &[taffy::NodeId])>,
    ) {
        self.scale = scale;
        // With no hosted paint to splice in, use the same retained scene as
        // any other Source. A widget registered on a different page should
        // not make this page rebuild its entire paint stream every frame.
        if !self.visible {
            self.source.paint_scene(scene, nodes, text, size, scale);
            self.drain();
            return;
        }
        if self.source.update_shader_scale(text, scale) {
            if let Some((parts, _)) = &mut parts {
                parts.invalidate();
            }
            // The snapshot predates DPI-dependent shader rebuilding. Refresh only
            // shader fragments, preserving this wrapper's hosted widget painting.
            for entity in &self.source.adapter.shader_nodes {
                let Some(logical) = self.source.adapter.nodes.get(entity) else {
                    continue;
                };
                if let Some(&index) = self.source.adapter.placed_indices.get(&logical.id)
                    && let Some(slot) = nodes.iter_mut().find(|node| node.node_id == logical.id)
                {
                    slot.paint.widget = self.source.adapter.placed[index].paint.widget.clone();
                }
            }
        }
        let paint_slot = self
            .node
            .filter(|_| self.visible)
            .and_then(|id| nodes.iter().position(|n| n.node_id == id));
        let original_paint = paint_slot.and_then(|index| {
            let slot = &mut nodes[index];
            let [w, h] = slot.content_size;
            self.widget.layout_changed(WidgetGeometry {
                content_size: [w, h],
                device_scale: scale,
                local_to_window: self.local_to_window,
                window_to_local: self.window_to_local,
            });
            let mut paint = PaintContext::new_clipped_with_radii_at(
                w,
                h,
                slot.paint.border_radii,
                scale,
                self.local_to_window,
                text,
            );
            self.widget.paint(&mut paint);
            slot.paint.widget.replace(Arc::new(paint.finish()))
        });
        if let (Some((parts, dirty_paint)), Some(index)) = (parts, paint_slot) {
            let adapter = &self.source.adapter;
            let dirty = std::iter::once(nodes[index].node_id)
                .chain(dirty_paint.iter().copied())
                .flat_map(|id| adapter.placed_chain(id))
                .map(|node| adapter.placed_indices[&node.node_id]);
            plico_renderer::scene::patch_hosted_scene(
                scene,
                nodes,
                text,
                size,
                self.base_color(),
                scale,
                parts,
                index,
                dirty,
            );
            self.source.adapter.stats.scene_parts_rebuilt = parts.rebuilt;
            self.source.adapter.stats.scene_parts_reused = parts.reused;
        } else {
            plico_renderer::scene::build_scene_scaled(
                scene,
                nodes,
                text,
                size.0,
                size.1,
                self.base_color(),
                scale,
            );
        }
        // Keep the placement snapshot independent of the widget's current
        // frame, which may own a texture or another short-lived resource.
        if let Some(index) = paint_slot {
            nodes[index].paint.widget = original_paint;
        }
        self.drain();
    }
    fn focus(&mut self, focused: bool) {
        if self.focused != focused {
            self.focused = focused;
            self.widget.focus_changed(focused && self.window_focused);
        }
    }
    fn sync_hosted_focus(&mut self) {
        let focused = self.visible
            && self.widget.accepts_input()
            && self.entity.is_some_and(|entity| {
                self.source.adapter.focused() == Some(entity)
                    && self
                        .source
                        .adapter
                        .modal_allows(&self.source.engine, entity)
            });
        self.focus(focused);
    }

    fn host_event(&mut self, event: UiEvent) -> EventResponse {
        let was_focused = self.focused;
        let mut response = self.source.handle_event(event);
        if self.widget.accepts_focus() {
            self.sync_hosted_focus();
        }
        if self.focused {
            response.text_input = Some(self.widget.accepts_text_input());
        } else if was_focused && response.text_input.is_none() {
            response.text_input = Some(false);
        }
        response.request_redraw |= was_focused != self.focused;
        response
    }
    fn poll_widget_changes(&mut self) -> WidgetChanges {
        let changed = self.widget.poll_async_changes();
        if changed.intersects(
            WidgetChanges::LAYOUT
                | WidgetChanges::VALUE
                | WidgetChanges::SELECTION
                | WidgetChanges::HOST_VIEW,
        ) {
            self.source.request_rebuild();
        }
        changed
    }

    fn prepare_surface_frame(
        &mut self,
        text: &mut TextContext,
        size: (u32, u32),
        force_declaration: bool,
    ) -> Result<(), plico_renderer::FrameSourceError> {
        self.source
            .prepare_frame(text, size, force_declaration)
            .map_err(|error| plico_renderer::FrameSourceError::new(error.to_string()))?;
        self.event_dirty = false;
        Ok(())
    }

    fn drain(&mut self) {
        while let Some(event) = self.widget.take_node_event() {
            if let Some(handler) = self.on_event
                && handler(&mut self.source.view, event)
            {
                self.source.request_rebuild();
                self.event_dirty = true;
            }
        }
    }
    fn hosted_access_allowed(&self, target: u64) -> bool {
        self.visible
            && self.entity.is_some_and(|entity| {
                entity.raw() == target
                    && self
                        .source
                        .engine
                        .node(entity)
                        .is_some_and(|node| !node.style.disabled)
                    && self
                        .source
                        .adapter
                        .modal_allows(&self.source.engine, entity)
            })
    }
    fn hosted_ime_queries_allowed(&self) -> bool {
        self.widget.accepts_text_input()
            && self
                .entity
                .is_some_and(|entity| self.hosted_access_allowed(entity.raw()))
    }
    fn local(&self, p: Point) -> Point {
        let m = self.window_to_local;
        Point {
            x: m[0] * p.x + m[2] * p.y + m[4],
            y: m[1] * p.x + m[3] * p.y + m[5],
        }
    }
    fn contains(&self, p: Point) -> bool {
        let p = self.local(p);
        self.entity
            .is_some_and(|e| self.source.adapter.modal_allows(&self.source.engine, e))
            && self
                .source
                .adapter
                .hit(
                    &self.source.engine,
                    p.x * self.local_to_window[0] + self.rect[0] as f64,
                    p.y * self.local_to_window[3] + self.rect[1] as f64,
                )
                .is_none()
            && p.x >= 0.
            && p.y >= 0.
            && p.x < self.rect[2] as f64
            && p.y < self.rect[3] as f64
            && self.widget.pointer_hit_test(p)
    }
}
impl<V: HostView, W: Widget> Drop for SurfaceSource<V, W> {
    fn drop(&mut self) {
        if self.mounted {
            self.widget.unmount();
        }
    }
}
impl<V: HostView, W: Widget> FrameSource for SurfaceSource<V, W> {
    fn set_embedded_view_underlays(&mut self, views: &[plico::EmbeddedViewKey]) {
        self.source.set_embedded_view_underlays(views);
    }

    fn set_embedded_view_tab_stops(&mut self, views: &[plico::EmbeddedViewKey]) {
        self.source.set_embedded_view_tab_stops(views);
    }

    fn composited_embedded_views(&self) -> Vec<plico_renderer::platform::EmbeddedViewPlacement> {
        self.source.composited_embedded_views()
    }

    fn embedded_view_placements(
        &self,
        scale: f64,
    ) -> Vec<plico_renderer::platform::EmbeddedViewPlacement> {
        self.source.embedded_view_placements(scale)
    }

    fn set_gpu_context(&mut self, context: Option<plico_renderer::source::GpuContext>) {
        self.source.set_gpu_context(context.clone());
        self.widget.set_gpu_context(context);
    }

    fn set_multi_click_settings(&mut self, settings: plico_renderer::MultiClickSettings) {
        self.source.set_multi_click_settings(settings);
        self.widget.set_multi_click_settings(settings);
    }
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.source.set_wake_callback(wake.clone());
        self.widget.set_wake_callback(wake);
    }
    fn poll_async(&mut self) -> bool {
        let changed = self.poll_widget_changes();
        self.drain();
        self.source.poll_async() | !changed.is_empty() | std::mem::take(&mut self.event_dirty)
    }
    fn take_native_drag(&mut self) -> Option<plico_renderer::NativeDragRequest> {
        self.source.take_native_drag()
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.drain();
        let (mut request, origin) = if let Some(mut request) = self.widget.take_effect() {
            if let EffectPayload::ContextMenuShow(menu) = &mut request.payload {
                let owner = self.source.window_resource_key();
                menu.window_id = owner;
                request.scope = EffectScope::Window(owner);
            }
            let id = request.id;
            (request, EffectOrigin::Widget(id))
        } else {
            let request = self.source.take_effect()?;
            let id = request.id;
            (request, EffectOrigin::View(id))
        };
        self.next_effect = self
            .next_effect
            .checked_add(1)
            .expect("surface effect IDs exhausted");
        request.id = EffectId(self.next_effect);
        self.pending_effects.insert(request.id, origin);
        Some(request)
    }

    fn complete_effect(&mut self, mut completion: EffectCompletion) {
        match self.pending_effects.remove(&completion.id) {
            Some(EffectOrigin::Widget(id)) => {
                completion.id = id;
                self.widget.complete_effect(completion);
                self.event_dirty |= !self.poll_widget_changes().is_empty();
            }
            Some(EffectOrigin::View(id)) => {
                completion.id = id;
                self.source.complete_effect(completion);
            }
            None => {}
        }
    }
    fn prepare_for_event(
        &mut self,
        text: &mut TextContext,
    ) -> Result<(), plico_renderer::FrameSourceError> {
        self.source.prepare_for_event(text)?;
        self.widget.prepare_for_event(text);
        Ok(())
    }
    fn prepare_for_input(
        &mut self,
        text: &mut TextContext,
        event: &UiEvent,
    ) -> Result<(), plico_renderer::FrameSourceError> {
        self.prepare_for_event(text)?;
        if self.focused
            && self.visible
            && let UiEvent::Key(key) = event
        {
            self.widget.prepare_for_key_event(text, key);
        }
        Ok(())
    }
    fn build_frame(&mut self, text: &mut TextContext, width: u32, height: u32) -> Vec<PlacedNode> {
        self.event_dirty = false;
        let nodes = self.source.build_frame(text, width, height);
        self.layout_surface(text, &nodes);
        nodes
    }
    fn try_build_frame(
        &mut self,
        text: &mut TextContext,
        width: u32,
        height: u32,
    ) -> Result<Vec<PlacedNode>, plico_renderer::FrameSourceError> {
        self.prepare_surface_frame(text, (width, height), true)?;
        let nodes = self.source.adapter.presented();
        self.layout_surface(text, &nodes);
        Ok(nodes)
    }
    fn paint_scene(
        &mut self,
        scene: &mut Scene,
        nodes: &[PlacedNode],
        text: &mut TextContext,
        size: (u32, u32),
        scale: f64,
    ) {
        self.paint_surface(scene, &mut nodes.to_vec(), text, size, scale, None);
    }
    fn render_frame(
        &mut self,
        scene: &mut Scene,
        text: &mut TextContext,
        (width, height): (u32, u32),
        scale: f64,
    ) -> Result<(usize, f64, f64), plico_renderer::FrameSourceError> {
        self.scale = scale;
        self.source.set_device_scale(scale);
        text.set_native_paragraph_scale(scale);
        let start = Instant::now();
        self.prepare_surface_frame(text, (width, height), false)?;
        let (mut cache, reused_placement) = match self.source.hosted_render.take() {
            Some(mut cache) if cache.text_generation == text.cache_generation() => {
                if cache.refresh_placements(&mut self.source) {
                    (cache, true)
                } else {
                    (HostedRenderCache::new(&mut self.source, text), false)
                }
            }
            _ => (HostedRenderCache::new(&mut self.source, text), false),
        };
        self.layout_surface(text, &cache.nodes);
        let build_ms = start.elapsed().as_secs_f64() * 1000.;
        let start = Instant::now();
        let parts = (reused_placement && cache.retain_scene)
            .then_some((&mut cache.parts, cache.dirty_paint.as_slice()));
        self.paint_surface(scene, &mut cache.nodes, text, (width, height), scale, parts);
        self.paint_debug_overlay(scene, &cache.nodes, text, scale);
        let node_count = cache.nodes.len();
        cache.backend_commits = self.source.batch_stats().backend_commits;
        self.source.hosted_render = Some(cache);
        Ok((node_count, build_ms, start.elapsed().as_secs_f64() * 1000.))
    }
    fn handle_event(&mut self, mut event: UiEvent) -> EventResponse {
        if self.focused
            && self
                .entity
                .is_some_and(|e| !self.source.adapter.modal_allows(&self.source.engine, e))
        {
            self.focus(false);
            self.captured = false;
        }
        if let UiEvent::Focus(focused) = event {
            self.window_focused = focused;
            self.widget.focus_changed(focused && self.focused);
            return self.source.handle_event(event);
        }
        if !self.widget.accepts_input() {
            self.focus(false);
            self.captured = false;
            return self.source.handle_event(event);
        }
        let route = match &mut event {
            UiEvent::Pointer(pointer) => {
                let inside = self.visible && self.contains(pointer.position);
                if pointer.phase == PointerPhase::Down {
                    let keep_focus = !inside
                        && self.focused
                        && self
                            .source
                            .hit_test(pointer.position)
                            .and_then(|entity| self.source.engine.node(entity))
                            .is_some_and(|node| node.style.pointer_keeps_focus);
                    if !keep_focus {
                        self.source
                            .adapter
                            .focus_hosted_target(&mut self.source.engine, inside);
                        self.focus(inside);
                    }
                    self.captured = inside;
                }
                let route = (inside || self.captured) && self.source.adapter.pressed.is_none();
                if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
                    self.captured = false;
                }
                if route {
                    pointer.position = self.local(pointer.position);
                }
                route
            }
            UiEvent::Wheel(wheel) => {
                let inside =
                    self.visible && self.widget.accepts_wheel() && self.contains(wheel.position);
                if inside {
                    wheel.position = self.local(wheel.position);
                }
                inside
            }
            UiEvent::Key(_) | UiEvent::TextInput(_) | UiEvent::Paste(_) | UiEvent::Ime(_) => {
                self.focused && self.visible
            }
            _ => false,
        };
        if route {
            self.widget.set_frame_time(self.source.event_frame_time());
            let result = self.widget.handle_event(&event);
            if !result.is_handled()
                && self.widget.accepts_focus()
                && matches!(&event, UiEvent::Key(key)
                    if key.phase == plico_renderer::KeyPhase::Down
                    && key.key == "Tab"
                    && (key.modifiers - plico::Modifiers::SHIFT).is_empty())
            {
                return self.host_event(event);
            }
            self.drain();
            // Non-text surfaces can decline window shortcuts without sending
            // localized pointer coordinates through the ordinary UI adapter.
            let fallback = !result.is_handled()
                && !self.widget.accepts_text_input()
                && matches!(&event, UiEvent::Key(key)
                    if key.phase == plico_renderer::KeyPhase::Down && !key.synthetic
                    && self.source.view.on_unhandled_key(key));
            if fallback
                || result.changes().intersects(
                    WidgetChanges::VALUE | WidgetChanges::SELECTION | WidgetChanges::HOST_VIEW,
                )
            {
                self.source.request_rebuild();
            }
            // Localized events belong to the surface even if the widget has
            // declined them; do not forward local coordinates to the outer UI.
            return EventResponse {
                handled: result.is_handled() || fallback,
                request_redraw: result.requests_redraw()
                    || result.changes().contains(WidgetChanges::HOST_VIEW)
                    || fallback,
                consume_key_text: result.consumes_key_text() || fallback,
                text_input: Some(self.focused && self.widget.accepts_text_input()),
                clipboard: result.clipboard_request().cloned(),
                ..EventResponse::IGNORED
            };
        }
        self.host_event(event)
    }
    fn ime_state(&self) -> Option<ImeState> {
        if !self.focused {
            return self.source.ime_state();
        }
        let state = self.widget.ime_state()?;
        let [x0, y0, x1, y1] = state.cursor_area;
        Some(ImeState {
            client_id: self.node.map_or(1, u64::from),
            cursor_area: [
                x0 as f64 + self.rect[0] as f64,
                y0 as f64 + self.rect[1] as f64,
                x1 as f64 + self.rect[0] as f64,
                y1 as f64 + self.rect[1] as f64,
            ],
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
        })
    }
    fn ime_text_for_range(&self, range: std::ops::Range<usize>) -> Option<String> {
        self.ime_query_text(range).map(|result| result.value)
    }
    fn ime_bounds_for_range(&self, range: std::ops::Range<usize>) -> Option<[f64; 4]> {
        self.ime_query_bounds(range).map(|result| result.value)
    }
    fn ime_query_text(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<String>> {
        if !self.focused {
            return self.source.ime_query_text(range);
        }
        self.hosted_ime_queries_allowed().then_some(())?;
        self.widget
            .ime_query_text(crate::text_input_client::document_range(range))
    }
    fn ime_query_bounds(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f64; 4]>> {
        if !self.focused {
            return self.source.ime_query_bounds(range);
        }
        self.hosted_ime_queries_allowed().then_some(())?;
        let result = self
            .widget
            .ime_query_bounds(crate::text_input_client::document_range(range))?;
        let [x0, y0, x1, y1] = result.value.map(f64::from);
        let [x, y, ..] = self.rect.map(f64::from);
        (x0.is_finite()
            && y0.is_finite()
            && x1.is_finite()
            && y1.is_finite()
            && x1 >= x0
            && y1 >= y0)
            .then(|| result.map(|_| [x + x0, y + y0, x + x1, y + y1]))
    }
    fn ime_character_index_for_point(&self, point: Point) -> Option<usize> {
        if !self.focused {
            return self.source.ime_character_index_for_point(point);
        }
        (self.hosted_ime_queries_allowed() && point.x.is_finite() && point.y.is_finite())
            .then_some(())?;
        self.widget.ime_character_index_for_point(self.local(point))
    }
    fn set_semantics_enabled(&mut self, enabled: bool) {
        self.source.set_semantics_enabled(enabled);
    }
    fn take_accessibility_announcements(&mut self) -> Vec<String> {
        self.source.take_accessibility_announcements()
    }
    fn semantic_snapshot(&self) -> Option<Arc<plico_renderer::SemanticSnapshot>> {
        let mut snapshot = self.source.semantic_snapshot()?;
        if !self.visible {
            return Some(snapshot);
        }
        let Some(id) = self.entity.map(plico::Entity::raw) else {
            return Some(snapshot);
        };
        let semantics = self.widget.accessibility();
        if semantics == plico_renderer::WidgetAccessibility::default() {
            return Some(snapshot);
        }
        let snapshot_mut = Arc::make_mut(&mut snapshot);
        if let Some(node) = snapshot_mut.nodes.iter_mut().find(|node| node.id == id) {
            if let Some(role) = semantics.role
                && matches!(
                    node.role,
                    plico_renderer::SemanticRole::Group | plico_renderer::SemanticRole::Generic
                )
            {
                node.role = role;
            }
            node.label = node.label.take().or(semantics.label);
            node.value = if semantics.value_is_sensitive {
                None
            } else {
                node.value.take().or(semantics.value)
            };
            node.disabled |= semantics.disabled.unwrap_or(false);
            node.states.read_only |= semantics.read_only;
            node.states.multiline |= semantics.multiline;
            if self.focused && self.window_focused && !node.disabled {
                snapshot_mut.focus = Some(id);
            }
            if !semantics.value_is_sensitive {
                snapshot_mut.hosted_text = self.widget.accessible_text().map(|mut text| {
                    text.origin = [self.rect[0], self.rect[1]];
                    (id, text)
                });
            }
            snapshot_mut.input_text.remove(&id);
        }
        Some(snapshot)
    }

    fn embedded_view_for_semantic_focus(&self, target: u64) -> Option<plico::EmbeddedViewKey> {
        self.source.embedded_view_for_semantic_focus(target)
    }
    fn handle_semantic_action(&mut self, action: plico_renderer::SemanticAction) -> bool {
        let hosted = match action {
            plico_renderer::SemanticAction::SetTextSelection {
                target,
                revision,
                selection,
            } if self.entity.map(plico::Entity::raw) == Some(target) => Some(
                self.hosted_access_allowed(target)
                    && self
                        .widget
                        .set_accessible_text_selection(revision, selection),
            ),
            plico_renderer::SemanticAction::ActivateTextLink {
                target,
                revision,
                start,
            } => Some(
                self.hosted_access_allowed(target)
                    && self.widget.activate_accessible_text_link(revision, start),
            ),
            _ => None,
        };
        if let Some(handled) = hosted {
            if handled {
                self.event_dirty = true;
                self.source.request_rebuild();
            }
            return handled;
        }
        let handled = self.source.handle_semantic_action(action);
        if handled {
            if self.widget.accepts_focus() {
                self.sync_hosted_focus();
            } else {
                self.focus(false);
            }
        }
        handled
    }
    fn base_color(&self) -> peniko::Color {
        self.source.base_color()
    }
    fn wants_display_refresh_rate(&self) -> bool {
        self.source.wants_display_refresh_rate()
    }
    fn push_frame_stats(&mut self, stats: &FrameStats) {
        self.source.push_frame_stats(stats);
    }
    fn augment_frame_stats(&self, stats: &mut FrameStats) {
        self.source.augment_frame_stats(stats);
        if self.visible {
            // Native widget paint is assembled here, outside Source's cache.
            stats.scene_commands = 0;
            stats.scene_reused = false;
        }
    }
    fn has_anim(&self) -> bool {
        self.source.has_anim() || self.event_dirty || self.layout_pending
    }
    fn animation_deadline(&self) -> Option<Instant> {
        [
            self.source.animation_deadline(),
            self.widget.animation_deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

#[cfg(test)]
mod placement_profile;

#[cfg(test)]
mod tests {
    use super::*;
    use plico::prelude::*;
    use plico_renderer::PaintCommand;

    struct EmptyWidget;
    impl plico_renderer::Widget for EmptyWidget {
        fn paint(&mut self, _: &mut PaintContext<'_>) {}
    }

    #[test]
    fn layout_feedback_schedules_one_frame_without_an_input_event() {
        use std::cell::Cell;
        use std::rc::Rc;

        struct View(Rc<Cell<bool>>);
        impl HostView for View {
            fn show(&mut self, ui: &mut UiContext<'_>) {
                column(ui)
                    .key("surface")
                    .width(if self.0.get() { 200 } else { 100 })
                    .height(32)
                    .end();
            }
        }
        struct Resize(Rc<Cell<bool>>);
        impl plico_renderer::Widget for Resize {
            fn paint(&mut self, _: &mut PaintContext<'_>) {}
            fn layout_feedback(&mut self, _: &mut TextContext) -> WidgetChanges {
                if self.0.replace(true) {
                    WidgetChanges::empty()
                } else {
                    WidgetChanges::LAYOUT
                }
            }
        }
        let shared = Rc::new(Cell::new(false));
        let mut source = SurfaceSource::new(View(shared.clone()), Resize(shared), "surface");
        let mut text = TextContext::new();
        source.build_frame(&mut text, 320, 200);
        assert_eq!(source.viewport_rect().unwrap()[2], 100.);
        assert!(source.has_anim());
        source.poll_async();
        assert!(source.has_anim());
        source.build_frame(&mut text, 320, 200);
        assert_eq!(source.viewport_rect().unwrap()[2], 200.);
        assert!(!source.has_anim());
    }

    #[test]
    fn inactive_surface_uses_the_retained_scene_and_reports_it() {
        struct StaticView;
        impl HostView for StaticView {
            fn show(&mut self, ui: &mut UiContext) {
                text(ui, "Retained content");
            }
        }
        let mut source = SurfaceSource::new(StaticView, EmptyWidget, "unused-slot");
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        source
            .render_frame(&mut scene, &mut text, (320, 200), 1.)
            .unwrap();
        let original = scene.clone();
        source
            .render_frame(&mut scene, &mut text, (320, 200), 1.)
            .unwrap();
        let mut stats = FrameStats::default();
        source.augment_frame_stats(&mut stats);
        assert!(stats.scene_reused);
        assert_eq!(stats.scene_commands as usize, original.commands.len());
        assert!(!original.commands.is_empty());
        assert_eq!(scene.commands, original.commands);
    }

    #[test]
    fn hosted_paint_only_updates_keep_the_view_declaration() {
        struct View(u16);
        impl HostView for View {
            fn show(&mut self, ui: &mut UiContext<'_>) {
                column(ui).key("surface").width(self.0).height(32).end();
            }
        }
        struct Picture(plico_renderer::WidgetRasterImage, WidgetChanges);
        impl plico_renderer::Widget for Picture {
            fn poll_async_changes(&mut self) -> WidgetChanges {
                std::mem::replace(&mut self.1, WidgetChanges::empty())
            }

            fn paint(&mut self, cx: &mut PaintContext<'_>) {
                cx.draw_raster_image(&self.0);
            }
        }
        let picture = |color| {
            plico_renderer::WidgetRasterImage::from_bitmap(
                &plico::Bitmap::from_rgba(1, 1, color).unwrap(),
            )
        };
        let mut source = SurfaceSource::new(
            View(100),
            Picture(picture(vec![255, 0, 0, 255]), WidgetChanges::empty()),
            "surface",
        );
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        let size = (320, 200);
        source
            .render_frame(&mut scene, &mut text, size, 1.)
            .unwrap();
        let first = scene.flattened().commands;
        let declarations = source.source.batch_stats().declaration_passes;
        assert!(declarations > 0);
        assert!(source.source.frame_diagnostics().backend.placed_node_clones > 0);

        source.widget = Picture(picture(vec![0, 0, 255, 255]), WidgetChanges::REDRAW);
        assert!(source.poll_async());
        source
            .render_frame(&mut scene, &mut text, size, 1.)
            .unwrap();
        assert_ne!(scene.flattened().commands, first);
        assert_eq!(source.source.batch_stats().declaration_passes, declarations);
        assert_eq!(
            source.source.frame_diagnostics().backend.placed_node_clones,
            0
        );

        source.source.view.0 = 148;
        source.widget.1 = WidgetChanges::HOST_VIEW;
        assert!(source.poll_async());
        source
            .render_frame(&mut scene, &mut text, size, 1.)
            .unwrap();
        assert_eq!(source.viewport_rect().unwrap()[2], 148.);
        assert!(source.source.frame_diagnostics().backend.placed_node_clones > 0);
        assert_eq!(
            source.source.batch_stats().declaration_passes,
            declarations + 1
        );
        source.try_build_frame(&mut text, size.0, size.1).unwrap();
        assert_eq!(
            source.source.batch_stats().declaration_passes,
            declarations + 2
        );
    }

    #[test]
    fn surface_paint_propagates_declaration_errors() {
        struct DuplicateKeys;
        impl HostView for DuplicateKeys {
            fn show(&mut self, ui: &mut UiContext) {
                text(ui, "first").key("duplicate");
                text(ui, "second").key("duplicate");
            }
        }
        let mut source = SurfaceSource::new(DuplicateKeys, EmptyWidget, "unused-slot");
        let error = source
            .render_frame(&mut Scene::new(), &mut TextContext::new(), (320, 200), 1.)
            .unwrap_err();
        assert!(error.to_string().contains("duplicate UI key"));
    }

    struct ShaderView;
    impl HostView for ShaderView {
        fn show(&mut self, cx: &mut UiContext) {
            static EFFECT: plico::ShaderAsset = plico::ShaderAsset::new(
                "fn plico_effect(uv: vec2f) -> vec4f { return vec4f(uv, 0., 1.); }",
            );
            plico::widgets::shader(cx, &EFFECT).width(320.).height(200.);
        }
    }

    #[test]
    fn hosted_surface_rebuilds_shader_textures_at_device_scale() {
        let mut source = SurfaceSource::new(ShaderView, EmptyWidget, "unused-slot");
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        // Includes fractional DPI, returning to 100%, and a later increase.
        for scale in [1., 1.75, 1., 2.] {
            source
                .render_frame(&mut scene, &mut text, (1120, 820), scale)
                .unwrap();
            let flattened = scene.flattened();
            let effects: Vec<_> = flattened
                .commands
                .iter()
                .filter_map(|command| {
                    if let PaintCommand::Shader { effect, .. } = command {
                        Some(effect)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(
                effects.len(),
                1,
                "shader must survive hosted surface painting"
            );
            assert_eq!(
                effects[0].physical_size(),
                [(320. * scale) as u16, (200. * scale) as u16]
            );
        }
    }
    #[test]
    fn hosted_widget_receives_host_click_interval_before_mount() {
        struct Capture(std::sync::Arc<std::sync::Mutex<Option<std::time::Duration>>>);
        impl plico_renderer::Widget for Capture {
            fn paint(&mut self, _: &mut PaintContext<'_>) {}
            fn set_multi_click_interval(&mut self, interval: std::time::Duration) {
                *self.0.lock().unwrap() = Some(interval);
            }
        }
        let value = std::sync::Arc::new(std::sync::Mutex::new(None));
        let mut source = SurfaceSource::new(ShaderView, Capture(value.clone()), "unused-slot");
        let interval = std::time::Duration::from_millis(900);
        source.set_multi_click_settings(plico_renderer::MultiClickSettings {
            interval,
            ..Default::default()
        });
        assert_eq!(*value.lock().unwrap(), Some(interval));
    }

    #[test]
    fn hosted_widget_receives_the_injected_frame_clock() {
        struct Capture(std::sync::Arc<std::sync::Mutex<Vec<plico::FrameTime>>>);
        impl plico_renderer::Widget for Capture {
            fn paint(&mut self, _: &mut PaintContext<'_>) {}
            fn set_frame_time(&mut self, time: plico::FrameTime) {
                self.0.lock().unwrap().push(time);
            }
        }
        let times = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let clock = plico::VirtualClock::default();
        let mut source = SurfaceSource::with_clock(
            ShaderView,
            Capture(times.clone()),
            "unused-slot",
            clock.clone(),
        );
        let mut text = TextContext::new();

        source.build_frame(&mut text, 640, 480);
        clock.advance(std::time::Duration::from_millis(25)).unwrap();
        source.build_frame(&mut text, 640, 480);

        assert_eq!(
            *times.lock().unwrap(),
            vec![
                plico::FrameTime::default(),
                plico::FrameTime {
                    now: std::time::Duration::from_millis(25),
                    delta: std::time::Duration::from_millis(25),
                },
            ]
        );
    }
}
