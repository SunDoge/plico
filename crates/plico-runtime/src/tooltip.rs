//! Host-clock tooltip presentation; no application state or retained callbacks.
mod popups;
use super::*;
use crate::selection::link::LinkTarget;
use plico::{InlineTooltipRequest, TooltipPreviewRequest};
use plico_renderer::Point;
use std::time::Duration;
// Match MyGO's desktop tooltip cadence: a deliberate first reveal, followed
// by a shorter warm window while moving between neighboring controls.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Node(Entity),
    Link(LinkTarget),
}

type VisualKey = (Target, Arc<str>, Theme, [f32; 4], u32, u32);
pub(super) struct Tooltips {
    pointer: Option<Point>,
    window_active: bool,
    hover: Option<Target>,
    since: Duration,
    focus: Option<Target>,
    focus_since: Duration,
    shown: Option<Target>,
    dismissed: Option<Target>,
    pub(super) open_tooltip_popups: Vec<(Entity, u64)>,
    popup_tips: Vec<popups::PopupTip>,
    native_menu: Option<(plico_renderer::platform::EffectId, Entity)>,
    tap_down: Option<(plico_renderer::PointerId, Entity)>,
    tapped: Option<Entity>,
    closing: Option<(Entity, Duration)>,
    last_visible: Option<Duration>,
    deadline: Option<Duration>,
    dirty: bool,
    ids: HashMap<Entity, u64>,
    layout_node: Option<NodeId>,
    visual: Option<VisualKey>,
    layer: Vec<PlacedNode>,
    preview_request: Option<TooltipPreviewRequest>,
    component_visible: bool,
}
impl Default for Tooltips {
    fn default() -> Self {
        Self {
            pointer: None,
            window_active: true,
            hover: None,
            since: Duration::ZERO,
            focus: None,
            focus_since: Duration::ZERO,
            shown: None,
            dismissed: None,
            open_tooltip_popups: Vec::new(),
            popup_tips: Vec::new(),
            native_menu: None,
            tap_down: None,
            tapped: None,
            closing: None,
            last_visible: None,
            deadline: None,
            dirty: false,
            ids: HashMap::new(),
            layout_node: None,
            visual: None,
            layer: Vec::new(),
            preview_request: None,
            component_visible: false,
        }
    }
}
impl Tooltips {
    pub(super) fn layer(&self) -> &[PlacedNode] {
        &self.layer
    }
    pub(super) fn needs_frame(&self, now: Duration) -> bool {
        self.dirty || self.deadline.is_some_and(|deadline| deadline <= now)
    }
    pub(super) fn take_preview_request(&mut self) -> Option<TooltipPreviewRequest> {
        self.preview_request.take()
    }
    pub(super) fn wake_deadline(&self) -> Option<Duration> {
        self.deadline
    }
}
impl Adapter {
    pub(super) fn presented(&mut self) -> Vec<PlacedNode> {
        self.stats.placed_node_clones += self.placed.len() + self.tips.layer.len();
        let mut nodes = self.placed.clone();
        nodes.extend_from_slice(&self.tips.layer);
        nodes
    }
    fn tooltip_owner(&self, engine: &Engine, entity: Entity) -> Option<Entity> {
        if !self.modal_allows(engine, entity) {
            return None;
        }
        if let Some(row) = self.unavailable_menu_row(engine, entity) {
            return engine.tooltip_text(row).map(|_| row);
        }
        let start = self.nodes.get(&entity)?.id;
        for placed in self.placed_chain(start) {
            let entity = *self.reverse.get(&placed.node_id)?;
            let node = engine.node(entity)?;
            if node.style.component_tooltip || engine.tooltip_text(entity).is_some() {
                return Some(entity);
            }
        }
        None
    }
    fn tooltip_anchor_visible(&self, entity: Entity) -> bool {
        let Some((width, height)) = self.viewport else {
            return false;
        };
        let Some(p) = self
            .nodes
            .get(&entity)
            .and_then(|n| self.placed_indices.get(&n.id))
            .map(|i| &self.placed[*i])
        else {
            return false;
        };
        self.visible_bounds(p.node_id).is_some_and(|rect| {
            rect[0].max(0.) < rect[2].min(width as f32)
                && rect[1].max(0.) < rect[3].min(height as f32)
        })
    }
    fn tooltip_hover(&self, engine: &Engine) -> Option<Target> {
        let point = self.tips.pointer?;
        let node = self.placed.iter().rev().find(|p| {
            self.visual_contains(p.node_id, point.x, point.y)
                && engine.inline_tooltip_portal().is_none_or(|(_, root)| {
                    self.reverse
                        .get(&p.node_id)
                        .is_none_or(|&entity| !modal::contains(engine, root, entity))
                })
        })?;
        let entity = *self.reverse.get(&node.node_id)?;
        if let Some(link) = self.link_at(engine, entity, point)
            && self
                .tooltip_link(engine, link)
                .is_some_and(|link| link.tooltip().is_some() || link.has_component_preview())
        {
            return Some(Target::Link(link));
        }
        self.tooltip_owner(engine, entity).map(Target::Node)
    }

    fn tooltip_link<'a>(
        &self,
        engine: &'a Engine,
        link: LinkTarget,
    ) -> Option<&'a plico::InlineLink> {
        if engine.node(link.owner)?.style.disabled || !self.modal_allows(engine, link.owner) {
            return None;
        }
        link.link(engine)
    }

    fn tooltip_focus(&self, engine: &Engine) -> Option<Target> {
        if let Some(link) = self.focused_inline_link(engine)
            && self
                .tooltip_link(engine, link)
                .is_some_and(|link| link.tooltip().is_some() || link.has_component_preview())
        {
            return Some(Target::Link(link));
        }
        let focused = self.focused?;
        if engine.node(focused)?.style.disabled
            && self.unavailable_menu_row(engine, focused) != Some(focused)
        {
            return None;
        }
        self.tooltip_owner(engine, focused).map(Target::Node)
    }

    fn tooltip_rect(
        &self,
        engine: &Engine,
        target: Target,
        pointer: Option<Point>,
    ) -> Option<[f32; 4]> {
        match target {
            Target::Node(entity) => {
                if !self.tooltip_anchor_visible(entity) {
                    return None;
                }
                let id = self.backend_id(entity)?;
                let node = self.placed.get(*self.placed_indices.get(&id)?)?;
                Some(self.visual_bounds(id).unwrap_or(node.rect))
            }
            Target::Link(link) => {
                let id = self.backend_id(link.owner)?;
                let rect = self.inline_tooltip_bounds(engine, link, pointer)?;
                let [left, top, right, bottom] = self.visible_bounds(id)?;
                let rect = [
                    rect[0].max(left),
                    rect[1].max(top),
                    rect[2].min(right),
                    rect[3].min(bottom),
                ];
                (rect[0] < rect[2] && rect[1] < rect[3]).then_some(rect)
            }
        }
    }

    pub(super) fn dismiss_tooltip(&mut self) {
        self.tips.dismissed = self.tips.shown.or(self.tips.hover).or(self.tips.focus);
        self.tips.tapped = None;
        self.tips.dirty = true;
    }

    // A drawn menu keeps the reason an unavailable item cannot be chosen on screen.
    fn unavailable_item_tip(&self, engine: &Engine, target: Option<Target>) -> bool {
        matches!(target, Some(Target::Node(e)) if self.unavailable_menu_row(engine, e) == Some(e))
    }

    fn instant_tooltip(engine: &Engine, target: Target) -> Option<plico::widgets::InstantTooltip> {
        let Target::Node(entity) = target else {
            return None;
        };
        engine.node(entity)?.style.instant_tooltip
    }
    pub(super) fn tooltip_event(&mut self, engine: &Engine, event: &UiEvent) -> bool {
        if self.tips.ids.is_empty() && !engine.has_inline_links() {
            return false;
        }
        match event {
            UiEvent::Pointer(pointer) => {
                let touch = pointer.properties.pointer_type == plico_renderer::PointerType::Touch;
                self.tips.pointer =
                    if matches!(pointer.phase, PointerPhase::Leave | PointerPhase::Cancel) {
                        None
                    } else {
                        Some(pointer.position)
                    };
                let mut hover = self.tooltip_hover(engine);
                let instant = hover.and_then(|target| match target {
                    Target::Node(e) if Self::instant_tooltip(engine, target).is_some() => Some(e),
                    _ => None,
                });
                if touch {
                    let id = pointer.properties.id;
                    match pointer.phase {
                        PointerPhase::Down => {
                            self.tips.tap_down = instant.map(|entity| (id, entity));
                            if self.tips.tapped != instant {
                                self.tips.tapped = None;
                            }
                        }
                        PointerPhase::Up => {
                            if let Some((down_id, entity)) = self.tips.tap_down.take()
                                && down_id == id
                                && instant == Some(entity)
                            {
                                self.tips.dismissed = None;
                                self.tips.tapped = Some(entity);
                            }
                        }
                        _ => {
                            if self.tips.tap_down.is_some_and(|(down_id, entity)| {
                                down_id == id
                                    && (instant != Some(entity)
                                        || matches!(
                                            pointer.phase,
                                            PointerPhase::Cancel | PointerPhase::Leave
                                        ))
                            }) {
                                self.tips.tap_down = None;
                            }
                        }
                    }
                    if instant.is_some() {
                        hover = None;
                        self.tips.pointer = None;
                    }
                } else if pointer.phase == PointerPhase::Down {
                    self.tips.tapped = None;
                    if instant.is_some() {
                        self.tips.dismissed = None;
                    }
                }
                if hover != self.tips.hover {
                    if let Some(previous) = self.tips.hover
                        && Self::instant_tooltip(engine, previous).is_some()
                        && self.tooltip_focus(engine) == Some(previous)
                    {
                        self.tips.dismissed = Some(previous);
                    }
                    if instant.is_some() && self.tips.dismissed == hover {
                        self.tips.dismissed = None;
                    }
                    self.tips.hover = hover;
                    self.tips.since = engine.time().now;
                }
                if pointer.phase == PointerPhase::Down
                    && instant.is_none()
                    && !self.unavailable_item_tip(engine, hover)
                {
                    self.dismiss_tooltip();
                }
                self.tips.dirty = true;
            }
            UiEvent::Key(key) if key.phase == KeyPhase::Down => {
                if key.key == "Escape" {
                    if self
                        .focused
                        .and_then(|e| engine.input(e))
                        .is_some_and(|(buffer, _)| buffer.is_composing())
                    {
                        return false;
                    }
                    let visible = self.tips.shown.is_some();
                    self.dismiss_tooltip();
                    return visible;
                }
                if matches!(key.key.as_str(), "Enter" | " " | "Space" | "ContextMenu")
                    || key.key == "F10" && key.modifiers == plico::Modifiers::SHIFT
                {
                    if self
                        .tooltip_focus(engine)
                        .is_some_and(|target| Self::instant_tooltip(engine, target).is_some())
                    {
                        self.tips.dismissed = None;
                    } else if !self.unavailable_item_tip(engine, self.tooltip_focus(engine)) {
                        self.dismiss_tooltip();
                    }
                }
                self.tips.dirty = true;
            }
            UiEvent::Focus(active) => {
                self.tips.window_active = *active;
                if !active {
                    self.tips.pointer = None;
                    self.tips.tapped = None;
                    self.tips.tap_down = None;
                }
                self.tips.dirty = true;
            }
            _ => {}
        }
        false
    }
    pub(super) fn update_tooltip(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        width: u32,
        height: u32,
    ) {
        let now = engine.time().now;
        self.tips.preview_request = None;
        // Description ids are stable for surviving entities and disjoint from all
        // actual semantic ids, including on future arena generation rollover.
        self.tips.ids.retain(|e, _| self.tooltip_nodes.contains(e));
        let missing = self.tooltip_nodes.iter().any(|e| {
            self.stats.tooltip_visits += 1;
            self.nodes
                .get(e)
                .is_some_and(|n| self.placed_indices.contains_key(&n.id))
                && !self.tips.ids.contains_key(e)
        });
        if missing || (self.stats.created > 0 && !self.tips.ids.is_empty()) {
            let mut occupied: HashSet<_> = self.nodes.keys().map(|e| semantic_id(*e)).collect();
            let mut old_ids = std::mem::take(&mut self.tips.ids)
                .into_iter()
                .collect::<Vec<_>>();
            old_ids.sort_unstable_by_key(|(entity, _)| entity.raw());
            for (e, id) in old_ids {
                if occupied.insert(id) {
                    self.tips.ids.insert(e, id);
                }
            }
            let mut next = u64::MAX;
            let mut tooltip_nodes = self.tooltip_nodes.iter().copied().collect::<Vec<_>>();
            tooltip_nodes.sort_unstable_by_key(|entity| entity.raw());
            for e in tooltip_nodes {
                self.stats.tooltip_visits += 1;
                if self
                    .nodes
                    .get(&e)
                    .is_some_and(|n| self.placed_indices.contains_key(&n.id))
                    && !self.tips.ids.contains_key(&e)
                {
                    while occupied.contains(&next) {
                        next = next.checked_sub(1).expect("semantic id space exhausted");
                    }
                    self.tips.ids.insert(e, next);
                    occupied.insert(next);
                }
            }
        }
        if self.tips.ids.is_empty() && !engine.has_inline_links() {
            if self.tips.shown.take().is_some() {
                self.stats.paint_writes += 1;
                self.stats.changes |= plico::Changes::PAINT | plico::Changes::SEMANTICS;
            }
            self.position_tooltip_preview(engine, None, width, height);
            self.tips.layer.clear();
            self.tips.visual = None;
            self.tips.deadline = None;
            self.tips.dirty = false;
            self.tips.hover = None;
            self.tips.focus = None;
            self.tips.popup_tips.clear();
            self.tips.closing = None;
            self.tips.tapped = None;
            return;
        }
        let hover = if self.tips.window_active {
            self.tooltip_hover(engine)
        } else {
            None
        };
        if hover != self.tips.hover {
            self.tips.hover = hover;
            self.tips.since = now;
        }
        let focus = if self.focus_visible && self.tips.window_active {
            self.tooltip_focus(engine)
        } else {
            None
        };
        if focus != self.tips.focus {
            self.tips.focus = focus;
            self.tips.focus_since = now;
        }
        if self
            .tips
            .dismissed
            .is_some_and(|e| Some(e) != hover && Some(e) != focus)
        {
            self.tips.dismissed = None;
        }
        self.sync_popup_tooltips(engine, hover, focus);
        let native_owner = engine
            .context_menu_opener()
            .or(self.tips.native_menu.map(|(_, owner)| owner))
            .and_then(|owner| {
                self.tooltip_owner(
                    engine,
                    engine.toolbar_overflow_proxy(owner).unwrap_or(owner),
                )
            })
            .map(Target::Node);
        if native_owner.is_some() && (native_owner == hover || native_owner == focus) {
            self.tips.dismissed = native_owner;
        }
        let available = |target: &Target| {
            Some(*target) != native_owner
                && Some(*target) != self.tips.dismissed
                && !self
                    .tips
                    .popup_tips
                    .iter()
                    .any(|tip| tip.owner.map(Target::Node) == Some(*target))
        };
        let keyboard = focus.filter(available);
        let hover = hover.filter(available);
        let was_visible = self.tips.component_visible || !self.tips.layer.is_empty();
        let delay = match engine.theme().metrics.tooltip_delay_ms {
            0 => Duration::from_millis(600),
            value => Duration::from_millis(value.max(0) as u64),
        };
        let warm_time = delay * 2 / 3;
        let warm = was_visible
            || self
                .tips
                .last_visible
                .is_some_and(|last| now.saturating_sub(last) <= warm_time);
        let ready = warm
            || now.saturating_sub(self.tips.since) >= delay
            || hover.is_some_and(|target| Self::instant_tooltip(engine, target).is_some());
        let hover_target = hover.filter(|_| ready).and_then(|target| {
            self.tooltip_rect(engine, target, self.tips.pointer)
                .map(|rect| (target, rect))
        });
        let keyboard_target = keyboard.and_then(|target| {
            self.tooltip_rect(engine, target, None)
                .map(|rect| (target, rect))
        });
        let visual = if keyboard.is_some()
            && (hover.is_none() || self.tips.focus_since >= self.tips.since)
        {
            keyboard_target
        } else {
            hover_target
        };
        let visual = visual.or_else(|| {
            let target = Target::Node(self.tips.tapped?);
            if Some(target) == native_owner {
                return None;
            }
            self.tooltip_rect(engine, target, None)
                .map(|rect| (target, rect))
        });
        let shown = visual.map(|(target, _)| target);
        self.tips.deadline = (shown.is_none() && hover.is_some() && !ready)
            .then(|| self.tips.since.saturating_add(delay));
        if was_visible {
            self.tips.last_visible = Some(now);
        }
        if shown != self.tips.shown {
            self.tips.closing = if shown.is_none() && !engine.display_preferences().reduce_motion {
                self.tips.shown.and_then(|previous| {
                    let Target::Node(e) = previous else {
                        return None;
                    };
                    let exit = Self::instant_tooltip(engine, previous)?.exit_ms;
                    (exit > 0).then_some((e, now + Duration::from_millis(u64::from(exit))))
                })
            } else {
                None
            };
            self.stats.paint_writes += 1;
            self.stats.changes |= plico::Changes::PAINT | plico::Changes::SEMANTICS;
        }
        self.tips.shown = shown;
        self.tips.dirty = false;
        let component = visual
            .and_then(|(target, rect)| {
                let Target::Link(link) = target else {
                    if let Target::Node(e) = target
                        && engine.node(e)?.style.component_tooltip
                    {
                        self.tips.preview_request = Some(TooltipPreviewRequest::Anchor(e));
                        let gap = Self::instant_tooltip(engine, target)
                            .map_or(6., |options| f32::from(options.gap));
                        return Some((e.raw(), rect, gap));
                    }
                    return None;
                };
                let inline = self.tooltip_link(engine, link)?;
                if !inline.has_component_preview() {
                    return None;
                }
                self.tips.preview_request =
                    Some(TooltipPreviewRequest::Inline(InlineTooltipRequest {
                        scope: self.inline_link_scope(link)?,
                        link: link.id,
                        destination: inline.url().to_owned(),
                    }));
                Some((link.id, rect, 6.))
            })
            .or_else(|| {
                let (entity, until) = self.tips.closing?;
                let target = Target::Node(entity);
                let options = Self::instant_tooltip(engine, target)?;
                let rect = self.tooltip_rect(engine, target, None)?;
                if now >= until || engine.display_preferences().reduce_motion {
                    self.tips.closing = None;
                    return None;
                }
                self.tips.deadline = Some(self.tips.deadline.map_or(until, |d| d.min(until)));
                self.tips.preview_request = Some(TooltipPreviewRequest::ClosingAnchor(entity));
                Some((entity.raw(), rect, f32::from(options.gap)))
            });
        self.position_tooltip_preview(engine, component, width, height);
        let waiting_for_preview = self.tips.preview_request.is_some()
            && self.tips.preview_request.as_ref() != engine.tooltip_preview_request();
        let text = visual.and_then(|(target, rect)| {
            let text = match target {
                Target::Node(entity) => engine.tooltip_text(entity),
                Target::Link(link) => self.tooltip_link(engine, link)?.tooltip(),
            }?;
            Some((target, rect, text))
        });
        let Some((target, rect, text)) =
            text.filter(|_| !self.tips.component_visible && !waiting_for_preview)
        else {
            if !self.tips.layer.is_empty() {
                self.stats.paint_writes += 1;
                self.stats.changes |= plico::Changes::PAINT | plico::Changes::SEMANTICS;
            }
            self.tips.layer.clear();
            self.tips.visual = None;
            return;
        };
        let text: Arc<str> = Arc::from(text);
        let key = (target, text.clone(), engine.theme(), rect, width, height);
        if self.tips.visual.as_ref() == Some(&key) {
            return;
        }
        let metrics = engine.theme().metrics;
        let style = plico::Style {
            font_size: metrics.font_size.saturating_sub(1).max(1),
            foreground: Token::Literal(engine.theme().surface),
            background: Some(Token::Literal(engine.theme().foreground)),
            radius: metrics.spacing as f32 * 1.25,
            shadow: Some(plico::BoxShadow {
                offset_x: 0.,
                offset_y: 2.,
                blur: 8.,
                spread: 0.,
                color: Token::Literal(0),
                opacity: 0.2,
            }),
            ..Default::default()
        };
        let paint = make_paint(
            Kind::Text,
            style,
            text,
            engine.theme(),
            (false, false, false, 0.),
            self.font_family.clone(),
        );
        let size = taffy::Style {
            align_self: Some(AlignItems::START),
            padding: Rect {
                left: length(metrics.space(2) as f32),
                right: length(metrics.space(2) as f32),
                top: length(metrics.spacing as f32 * 1.25),
                bottom: length(metrics.spacing as f32 * 1.25),
            },
            max_size: Size {
                width: length((metrics.space(80) as f32).min((width as f32 - 16.).max(0.))),
                height: length((height as f32 - 16.).max(0.)),
            },
            ..Default::default()
        };
        let id = if let Some(id) = self.tips.layout_node {
            self.tree.set_style(id, size).unwrap();
            self.tree.set_node_context(id, Some(paint)).unwrap();
            self.tree.mark_dirty(id).unwrap();
            id
        } else {
            let id = self.tree.new_leaf_with_context(size, paint).unwrap();
            self.tips.layout_node = Some(id);
            id
        };
        self.stats.tooltip_layout_runs += 1;
        let mut layer = compute_and_walk_with_scroll(
            &mut self.tree,
            id,
            width as f32,
            height as f32,
            tcx,
            &HashMap::new(),
        );
        if let Some(p) = layer.first_mut() {
            let w = p.rect[2] - p.rect[0];
            let h = p.rect[3] - p.rect[1];
            let [x, y] = tooltip_position(rect, [w, h], width, height);
            p.rect = [x, y, x + w, y + h];
            p.content_origin[0] += x;
            p.content_origin[1] += y;
            p.clip = Some([0., 0., width as f32, height as f32]);
        }
        self.tips.layer = layer;
        self.tips.visual = Some(key);
        self.stats.paint_writes += 1;
        self.stats.changes |= plico::Changes::PAINT | plico::Changes::SEMANTICS;
    }
    fn position_tooltip_preview(
        &mut self,
        engine: &Engine,
        active: Option<(u64, [f32; 4], f32)>,
        width: u32,
        height: u32,
    ) {
        self.tips.component_visible = false;
        let Some((link, root)) = engine.inline_tooltip_portal() else {
            return;
        };
        let Some(id) = engine
            .node(root)
            .and_then(|node| node.children.first())
            .and_then(|&pane| self.backend_id(pane))
        else {
            return;
        };
        let Some(&index) = self.placed_indices.get(&id) else {
            return;
        };
        let visible = active.filter(|(active, _, _)| {
            link == *active
                && self.tips.preview_request.as_ref() == engine.tooltip_preview_request()
        });
        let translation = visible.map_or([0.; 2], |(_, anchor, gap)| {
            let [l, t, r, b] = self.placed[index].rect;
            let [x, y] = tooltip_position_with_gap(anchor, [r - l, b - t], width, height, gap);
            [x - l, y - t]
        });
        self.tips.component_visible = visible.is_some();
        if self.project_overlay_child(id, f32::from(visible.is_some()), translation) {
            self.scene_dirty_nodes.insert(id);
            self.stats.paint_writes += 1;
            self.stats.changes |= plico::Changes::PAINT | plico::Changes::TRANSFORM;
            self.update_presentation_subtree(id);
        }
    }

    pub(super) fn tooltip_description(&self, engine: &Engine, e: Entity) -> Option<u64> {
        let n = engine.node(e)?;
        if !n.interactive() || n.kind == Kind::Overlay {
            return None;
        }
        self.tips.ids.get(&self.tooltip_owner(engine, e)?).copied()
    }
    pub(super) fn tooltip_semantics(
        &self,
        engine: &Engine,
        nodes: &mut Vec<plico_renderer::SemanticNode>,
    ) {
        use plico_renderer::{SemanticNode, SemanticRole, SemanticStates};
        let mut descriptions = Vec::new();
        for (index, p) in self.placed.iter().enumerate() {
            let Some(e) = self.reverse.get(&p.node_id).copied() else {
                continue;
            };
            let Some(id) = self.tips.ids.get(&e).copied() else {
                continue;
            };
            let label = engine.tooltip_text(e).map(str::to_owned);
            if let Some(group) = nodes.get_mut(index).filter(|n| n.id == semantic_id(e)) {
                group.children.push(id);
            }
            descriptions.push(SemanticNode {
                id,
                role: SemanticRole::Tooltip,
                label,
                value: None,
                numeric_value: None,
                min_numeric_value: None,
                max_numeric_value: None,
                numeric_value_step: None,
                bounds: if self.tips.shown == Some(Target::Node(e)) {
                    if self.tips.component_visible {
                        engine
                            .inline_tooltip_portal()
                            .and_then(|(_, root)| engine.node(root)?.children.first().copied())
                            .and_then(|pane| self.visual_bounds(self.backend_id(pane)?))
                            .unwrap_or([0.; 4])
                    } else {
                        self.tips.layer.first().map_or([0.; 4], |p| p.rect)
                    }
                } else {
                    [0.; 4]
                },
                children: Vec::new(),
                controls: Vec::new(),
                described_by: Vec::new(),
                relations: None,
                active_descendant: None,
                disabled: false,
                states: SemanticStates::default(),
            });
        }
        nodes.extend(descriptions);
    }
}

fn tooltip_position(rect: [f32; 4], [w, h]: [f32; 2], width: u32, height: u32) -> [f32; 2] {
    tooltip_position_with_gap(rect, [w, h], width, height, 6.)
}

fn tooltip_position_with_gap(
    rect: [f32; 4],
    [w, h]: [f32; 2],
    width: u32,
    height: u32,
    gap: f32,
) -> [f32; 2] {
    let margin = 8f32.min(width as f32 / 2.);
    let x = ((rect[0] + rect[2] - w) / 2.).clamp(margin, (width as f32 - margin - w).max(margin));
    let y = if rect[1] >= h + 8. + gap {
        rect[1] - h - gap
    } else {
        rect[3] + gap
    };
    [x, y.clamp(0., (height as f32 - h).max(0.))]
}
