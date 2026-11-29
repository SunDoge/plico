//! Pointer capture and preview for value dragging and collection reordering.
use super::{touch_scroll::TOUCH_SLOP, *};
use kurbo::{Affine, RoundedRect};
use peniko::Fill;
use plico::{CollectionEvent, NativeDragPreview, NativeDragRequest};
use plico_renderer::{PaintScene, Point, PointerEvent, PointerId, PointerType, paint::Scene};

// MyGO ui/dragdrop.go uses four logical pixels to distinguish a drag.
const DRAG_START: f64 = 4.;
const HOLD_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy)]
enum TouchDrag {
    Holding { deadline: Duration, point: Point },
    Ready,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragKind {
    Reorder,
    Rows,
    Element,
    Native,
}

#[derive(Clone, Copy)]
pub(super) struct CollectionDrag {
    owner: Entity,
    source: Entity,
    pointer: PointerId,
    origin: Point,
    started: bool,
    kind: DragKind,
    // Tables have their own vertical body below the column header.
    body: Option<Entity>,
    last_scroll: Duration,
    touch: Option<TouchDrag>,
}

impl CollectionDrag {
    fn is_value(self) -> bool {
        matches!(self.kind, DragKind::Rows | DragKind::Element)
    }

    fn is_enabled(self, engine: &Engine) -> bool {
        let Some(node) = engine.node(self.owner) else {
            // Keep the snapshot and payload when a dragged element unmounts.
            return self.kind == DragKind::Element && self.started;
        };
        !node.style.disabled
            && match self.kind {
                DragKind::Reorder => node.style.collection_reorder,
                DragKind::Rows => node.style.collection_drag_rows,
                DragKind::Element => engine.is_value_drag_source(self.owner),
                DragKind::Native => engine.is_native_drag_source(self.owner),
            }
    }
}

pub(super) struct CollectionPreview {
    nodes: Vec<PlacedNode>,
    size: (u32, u32),
    grab: [f64; 2],
    grab_local: [f64; 2],
    fragment: Option<(u64, Scene)>,
    badge: Option<Badge>,
}

struct Badge {
    scale: f64,
    count: usize,
    theme: Theme,
    height: f64,
    fragment: Scene,
}

impl Badge {
    fn new(text: &mut TextContext, scale: f64, theme: Theme, count: usize) -> Self {
        let [_, red, green, blue] = theme.on_accent.to_be_bytes();
        let layout = plico_renderer::text::layout_text_styled(
            text,
            count.to_string().into(),
            f32::from(theme.metrics.font_size.saturating_sub(2)),
            600.,
            false,
            None,
            plico_renderer::style::TextAlign::Start,
            [red, green, blue, 255],
            Arc::from([]),
            None,
            None,
        );
        let text_width = f64::from(layout.width());
        let height = f64::from(layout.height()) + 4.;
        let width = (text_width + 10.).max(height);
        let mut fragment = Scene::new();
        let density = Affine::scale(scale);
        fragment.fill(
            Fill::NonZero,
            density,
            rgb(theme.accent),
            None,
            &RoundedRect::new(0., 0., width, height, height * 0.5),
        );
        plico_renderer::scene::draw_text_layout_into(
            &mut fragment,
            text,
            &layout,
            Affine::IDENTITY,
            density * Affine::translate(((width - text_width) * 0.5, 2.)),
            scale,
        );
        Self {
            scale,
            count,
            theme,
            height,
            fragment,
        }
    }
}

impl CollectionPreview {
    fn capture(
        adapter: &Adapter,
        drag: CollectionDrag,
        grab_local: Option<[f64; 2]>,
    ) -> Option<Self> {
        let id = adapter.backend_id(drag.source)?;
        let index = *adapter.placed_indices.get(&id)?;
        let root = adapter.placed.get(index)?;
        let [left, top, ..] = root.rect.map(f64::from);
        let grab_local = grab_local.or_else(|| {
            let press = adapter.layout_point(id, drag.origin.x, drag.origin.y)?;
            Some([press.x - left, press.y - top])
        })?;
        let anchor =
            root.world_transform * kurbo::Point::new(left + grab_local[0], top + grab_local[1]);
        let bounds = adapter.visual_rect(id, root.rect.map(f64::from))?;
        let margin = 16.;
        let origin = [bounds[0] - margin, bounds[1] - margin];
        let transform = Affine::translate((-origin[0], -origin[1]));
        let depth = root.depth;
        let mut nodes = vec![root.clone()];
        nodes.extend(
            adapter.placed[index + 1..]
                .iter()
                .take_while(|node| node.depth > depth)
                .cloned(),
        );
        for node in &mut nodes {
            node.depth -= depth;
            node.world_transform = transform * node.world_transform;
            if node.clip_depth.is_some_and(|clip_depth| clip_depth < depth) {
                node.clip = None;
                node.clip_depth = None;
            } else if let Some(clip_depth) = &mut node.clip_depth {
                *clip_depth -= depth;
            }
        }
        nodes[0].parent_node_id = None;
        nodes[0].paint.opacity = 0.75;
        Some(Self {
            nodes,
            size: (
                (bounds[2] - bounds[0] + margin * 2.).ceil() as u32,
                (bounds[3] - bounds[1] + margin * 2.).ceil() as u32,
            ),
            grab: [anchor.x - origin[0], anchor.y - origin[1]],
            grab_local,
            fragment: None,
            badge: None,
        })
    }
}

impl Adapter {
    pub(crate) fn has_collection_pointer_capture(&self) -> bool {
        self.collection_drag.is_some()
    }

    pub(crate) fn paint_collection_drag(
        &mut self,
        engine: &Engine,
        scene: &mut Scene,
        text: &mut TextContext,
        scale: f64,
    ) {
        let Some(drag) = self.collection_drag else {
            return;
        };
        if !self.modal_allows(engine, drag.owner)
            || !drag.is_enabled(engine)
            || (drag.is_value() && !engine.has_drag_value(drag.owner))
        {
            return;
        }
        if drag.started
            && let Some((x, y)) = self.pointer_position
            && let Some(body) = drag.body
            && let Some((_, boundary, bounds)) =
                self.row_drop_target(engine, drag.owner, body, Point { x, y })
        {
            let [left, top, right, bottom] = bounds.map(f64::from);
            let y = f64::from(boundary);
            scene.push_clip_layer(
                Affine::scale(scale),
                &kurbo::Rect::new(left, top, right, bottom),
            );
            let ink = rgb(engine.theme().accent);
            scene.fill(
                Fill::NonZero,
                Affine::scale(scale),
                ink,
                None,
                &RoundedRect::new(left + 4., y - 1., right, y + 1., 1.),
            );
            scene.fill(
                Fill::NonZero,
                Affine::scale(scale),
                ink,
                None,
                &RoundedRect::new(left, y - 4., left + 8., y + 4., 4.),
            );
            scene.pop_layer();
        }
        let (Some((x, y)), Some(preview)) =
            (self.pointer_position, &mut self.collection_drag_preview)
        else {
            return;
        };
        let (_, fragment) = preview
            .fragment
            .take()
            .filter(|(density, _)| *density == scale.to_bits())
            .unwrap_or_else(|| {
                let mut fragment = Scene::new();
                plico_renderer::scene::build_presented_scene_scaled_layers(
                    &mut fragment,
                    &[&preview.nodes],
                    text,
                    preview.size.0,
                    preview.size.1,
                    Color::TRANSPARENT,
                    scale,
                );
                (scale.to_bits(), fragment)
            });
        let offset = ((x - preview.grab[0]) * scale, (y - preview.grab[1]) * scale);
        scene.append_cached_scene(fragment.clone(), Affine::translate(offset));
        preview.fragment = Some((scale.to_bits(), fragment));
        let count = engine.collection_drag_count(drag.owner);
        let theme = engine.theme();
        if count > 1 {
            if preview.badge.as_ref().is_none_or(|badge| {
                badge.scale != scale || badge.count != count || badge.theme != theme
            }) {
                preview.badge = Some(Badge::new(text, scale, theme, count));
            }
            if let Some(badge) = &preview.badge {
                scene.append_cached_scene(
                    badge.fragment.clone(),
                    Affine::translate(((x + 10.) * scale, (y - badge.height - 10.) * scale)),
                );
            }
        }
    }

    pub(super) fn arm_collection_drag(
        &mut self,
        engine: &Engine,
        hit: Option<Entity>,
        pointer: PointerEvent,
    ) -> bool {
        let touch = pointer.properties.pointer_type == PointerType::Touch;
        if touch && !pointer.properties.primary {
            return false;
        }
        // Controls that consume pointer motion keep it, even when wrapped
        // in a drag source. Click-only children can hand off at the threshold.
        let control_owns_moves = hit
            .and_then(|entity| engine.node(entity))
            .is_some_and(|node| {
                matches!(
                    node.kind,
                    Kind::TextInput | Kind::Slider | Kind::ValueControl
                ) || node.style.table_column_control.is_some()
                    || node.style.tracks_pointer_drag
            });
        if control_owns_moves {
            return false;
        }
        let surface =
            if !touch && (engine.has_value_drag_sources() || engine.has_native_drag_sources()) {
                self.hit_surface(engine, pointer.position)
            } else {
                hit
            };
        let source =
            std::iter::successors(surface, |&entity| engine.parent(entity)).find_map(|entity| {
                let node = engine.node(entity)?;
                if node.style.disabled || !self.modal_allows(engine, entity) {
                    return None;
                }
                if !touch && engine.is_native_drag_source(entity) {
                    return Some((entity, entity, DragKind::Native));
                }
                if !touch && engine.is_value_drag_source(entity) {
                    return Some((entity, entity, DragKind::Element));
                }
                if node.kind != Kind::CollectionItem {
                    return None;
                }
                let owner = Self::collection_owner(engine, entity)?;
                let style = &engine.node(owner)?.style;
                if style.disabled {
                    return None;
                }
                if style.collection_drag_rows && !touch {
                    Some((owner, entity, DragKind::Rows))
                } else if style.collection_reorder && Some(entity) == hit {
                    Some((owner, entity, DragKind::Reorder))
                } else {
                    None
                }
            });
        let Some((owner, source, kind)) = source else {
            return false;
        };
        let body = self
            .backend_id(source)
            .filter(|_| kind == DragKind::Reorder)
            .and_then(|id| {
                self.placed_ancestors(id)
                    .take_while(|node| self.reverse.get(&node.node_id) != Some(&owner))
                    .find(|node| node.scroll.scrollable[1])
                    .and_then(|node| self.reverse.get(&node.node_id).copied())
            });
        if touch {
            self.touch_scroll_samples.clear();
            self.touch_scroll_samples
                .push(engine.time().now, pointer.position);
        }
        self.collection_drag = Some(CollectionDrag {
            owner,
            source,
            pointer: pointer.properties.id,
            origin: pointer.position,
            started: false,
            kind,
            body,
            last_scroll: engine.time().now,
            touch: touch.then_some(TouchDrag::Holding {
                deadline: engine.time().now.saturating_add(HOLD_DELAY),
                point: pointer.position,
            }),
        });
        touch
    }

    pub(crate) fn collection_hold_deadline(&self) -> Option<Duration> {
        match self.collection_drag?.touch? {
            TouchDrag::Holding { deadline, .. } => Some(deadline),
            TouchDrag::Ready => None,
        }
    }

    pub(crate) fn advance_collection_hold(&mut self, engine: &mut Engine) -> bool {
        let Some(mut drag) = self.collection_drag else {
            return false;
        };
        let Some(TouchDrag::Holding { deadline, point }) = drag.touch else {
            return false;
        };
        if engine.time().now < deadline {
            return false;
        }
        if !drag.is_enabled(engine) || !self.touch_source_is_current(engine, drag) {
            self.finish_collection_drag(engine, drag, None);
            return true;
        }
        drag.touch = Some(TouchDrag::Ready);
        self.collection_drag = Some(drag);
        self.pressed = Some(drag.source);
        engine.set_pressed(self.pressed);
        self.reset_activation_click();
        if (point.x - drag.origin.x).hypot(point.y - drag.origin.y) >= DRAG_START
            && self.begin_collection_drag(engine, drag)
            && drag.body.is_none()
        {
            let position = self.collection_position(engine, drag.owner, point);
            engine.queue_collection_event(drag.owner, CollectionEvent::ReorderMoved(position));
        }
        true
    }

    fn touch_source_is_current(&self, engine: &Engine, drag: CollectionDrag) -> bool {
        engine
            .node(drag.source)
            .is_some_and(|node| !node.style.disabled)
            && self.modal_allows(engine, drag.source)
            && self
                .backend_id(drag.source)
                .is_some_and(|id| self.visual_contains(id, drag.origin.x, drag.origin.y))
    }

    fn collection_position(
        &self,
        engine: &Engine,
        owner: Entity,
        point: Point,
    ) -> Option<[f32; 2]> {
        let id = self.backend_id(owner)?;
        let hit = self.hit(engine, point.x, point.y)?;
        if !modal::contains(engine, owner, hit) || !self.visual_contains(id, point.x, point.y) {
            return None;
        }
        let local = self.layout_point(id, point.x, point.y)?;
        let rect = self.placed[*self.placed_indices.get(&id)?].rect;
        Some([local.x as f32 - rect[0], local.y as f32 - rect[1]])
    }

    fn row_drop_target(
        &self,
        engine: &Engine,
        owner: Entity,
        body: Entity,
        point: Point,
    ) -> Option<(usize, f32, [f32; 4])> {
        let id = self.backend_id(body)?;
        if !self.visual_contains(id, point.x, point.y) {
            return None;
        }
        if self
            .hit(engine, point.x, point.y)
            .is_some_and(|hit| !modal::contains(engine, owner, hit))
        {
            return None;
        }
        let bounds = self.visible_bounds(id)?;
        let start = *self.placed_indices.get(&id)?;
        let depth = self.placed[start].depth;
        let mut before = None;
        let mut preceding = None;
        for row in self.placed[start + 1..]
            .iter()
            .take_while(|row| row.depth > depth)
        {
            // The table row lives inside the virtual list's measurement wrapper.
            if row.depth != depth + 2 {
                continue;
            }
            let Some((position, count, _)) = self
                .reverse
                .get(&row.node_id)
                .and_then(|&entity| engine.node(entity))
                .filter(|node| {
                    matches!(
                        node.style.role,
                        Some(plico::WidgetRole::TableRow | plico::WidgetRole::TreeItem)
                    )
                })
                .and_then(|node| node.style.collection_item)
            else {
                continue;
            };
            let [_, top, _, bottom] = self.visual_bounds(row.node_id)?;
            if point.y < f64::from((top + bottom) * 0.5) {
                if before.is_none_or(|(stored, _)| position - 1 < stored) {
                    before = Some((position - 1, top));
                }
            } else if preceding.is_none_or(|(stored, _)| position > stored) {
                preceding = Some((position.min(count), bottom));
            }
        }
        before
            .or(preceding)
            .map(|(index, y)| (index, y.clamp(bounds[1], bounds[3]), bounds))
    }

    fn drag_scroll(&self, engine: &Engine) -> Option<(NodeId, f32, f32, f32)> {
        let drag = self.collection_drag.filter(|drag| drag.started)?;
        if !self.modal_allows(engine, drag.owner) || !drag.is_enabled(engine) {
            return None;
        }
        let (x, y) = self.pointer_position?;
        let id = if drag.is_value() {
            if !engine.has_drag_value(drag.owner) {
                return None;
            }
            let hit = self.hit_surface(engine, Point { x, y })?;
            let id = self.backend_id(hit)?;
            self.placed_chain(id)
                .find(|node| {
                    node.scroll.scrollable[1] && self.input_scrollbar(node.node_id).is_none()
                })?
                .node_id
        } else {
            self.backend_id(drag.body?)?
        };
        let [left, top, right, bottom] = self.visible_bounds(id)?;
        if x < f64::from(left)
            || x >= f64::from(right)
            || y < f64::from(top)
            || y >= f64::from(bottom)
        {
            return None;
        }
        let scroll = self.placed[*self.placed_indices.get(&id)?].scroll;
        let local = self.layout_point(id, x, y)?;
        let delta =
            crate::scroll_motion::edge_scroll_speed(local.y as f32, scroll.port[1], scroll.port[3]);
        let offset = self
            .scroll_offsets
            .get(&id)
            .map_or(scroll.offset[1], |offset| offset[1]);
        ((delta < 0. && offset > 0.) || (delta > 0. && offset < scroll.range[1])).then_some((
            id,
            offset,
            scroll.range[1],
            delta,
        ))
    }

    pub(crate) fn collection_drag_scroll_pending(&self, engine: &Engine) -> bool {
        self.drag_scroll(engine).is_some()
    }

    pub(crate) fn advance_collection_drag(&mut self, now: Duration, engine: &Engine) -> bool {
        let target = self.drag_scroll(engine);
        let Some(drag) = &mut self.collection_drag else {
            return false;
        };
        let elapsed = (now.saturating_sub(drag.last_scroll).as_secs_f32() * 60.).min(3.);
        drag.last_scroll = now;
        if let Some((id, offset, range, delta)) = target {
            let next = (offset + delta * elapsed).clamp(0., range);
            if next != offset {
                self.scroll_to(id, 1, next, false, now);
                return true;
            }
        }
        false
    }

    pub(crate) fn refresh_value_drag_preview(&mut self) {
        let Some(drag) = self
            .collection_drag
            .filter(|drag| drag.started && drag.is_value())
        else {
            return;
        };
        if self.stats.paint_writes == 0
            && self.stats.layout_runs == 0
            && self.stats.flatten_visits == 0
            && !self.stats.changes.contains(plico::Changes::TRANSFORM)
        {
            return;
        }
        let grab = self
            .collection_drag_preview
            .as_ref()
            .map(|preview| preview.grab_local);
        // Unmounting a source keeps the last successfully committed preview.
        if let Some(preview) = CollectionPreview::capture(self, drag, grab) {
            self.collection_drag_preview = Some(preview);
        }
    }

    pub(crate) fn retarget_value_drag(&mut self, engine: &mut Engine) -> bool {
        let Some(drag) = self
            .collection_drag
            .filter(|drag| drag.started && drag.is_value())
        else {
            return false;
        };
        if !engine.has_drag_value(drag.owner) {
            self.collection_drag = None;
            self.collection_drag_preview = None;
            return false;
        }
        if !drag.is_enabled(engine) || !self.modal_allows(engine, drag.owner) {
            self.finish_collection_drag(engine, drag, None);
            return true;
        }
        let pressed = engine.node(drag.source).map(|_| drag.source);
        if self.pressed != pressed {
            self.pressed = pressed;
            engine.set_pressed(pressed);
        }
        let target = self
            .pointer_position
            .and_then(|(x, y)| self.value_drop_target(engine, Point { x, y }));
        engine.set_drag_over(target)
    }

    fn finish_collection_drag(
        &mut self,
        engine: &mut Engine,
        drag: CollectionDrag,
        point: Option<Point>,
    ) {
        self.collection_drag = None;
        self.collection_drag_preview = None;
        if drag.started || drag.touch.is_some() {
            self.pressed = None;
            engine.set_pressed(self.keyboard_pressed);
            self.reset_activation_click();
        }
        if drag.started {
            if let Some(point) = point {
                self.pointer_position = Some((point.x, point.y));
                self.hovered = self.hit(engine, point.x, point.y);
            }
            if drag.is_value() {
                let target = point.and_then(|point| self.value_drop_target(engine, point));
                engine.end_value_drag(target, point.map(|point| [point.x, point.y]));
                return;
            }
            let event = if let Some(body) = drag.body {
                CollectionEvent::ReorderRowsFinished(point.and_then(|point| {
                    self.row_drop_target(engine, drag.owner, body, point)
                        .map(|(index, ..)| index)
                }))
            } else {
                CollectionEvent::ReorderFinished(
                    point.and_then(|point| self.collection_position(engine, drag.owner, point)),
                )
            };
            engine.queue_collection_event(drag.owner, event);
        }
    }

    fn begin_collection_drag(&mut self, engine: &mut Engine, mut drag: CollectionDrag) -> bool {
        if drag.kind == DragKind::Element {
            if !engine.begin_element_drag(drag.owner) {
                self.collection_drag = None;
                return false;
            }
        } else {
            let Some((position, _, _)) = engine
                .node(drag.source)
                .and_then(|node| node.style.collection_item)
            else {
                self.collection_drag = None;
                return false;
            };
            let event = if drag.kind == DragKind::Rows {
                CollectionEvent::DragRows(position - 1)
            } else {
                CollectionEvent::ReorderStarted(position - 1)
            };
            engine.queue_collection_event(drag.owner, event);
        }
        drag.started = true;
        drag.last_scroll = engine.time().now;
        self.collection_drag = Some(drag);
        self.collection_drag_preview = CollectionPreview::capture(self, drag, None);
        self.hovered = None;
        self.reset_activation_click();
        true
    }

    fn collection_touch_move(
        &mut self,
        engine: &Engine,
        mut drag: CollectionDrag,
        point: Point,
        declare: &mut bool,
    ) -> bool {
        let Some(TouchDrag::Holding { deadline, .. }) = drag.touch else {
            return false;
        };
        *declare = false;
        self.pointer_position = Some((point.x, point.y));
        if (point.x - drag.origin.x).hypot(point.y - drag.origin.y) < TOUCH_SLOP {
            drag.touch = Some(TouchDrag::Holding { deadline, point });
            self.collection_drag = Some(drag);
        } else {
            self.collection_drag = None;
            self.begin_touch_pan(engine, drag.pointer, drag.origin, point);
        }
        true
    }

    pub(super) fn collection_drag_event(
        &mut self,
        engine: &mut Engine,
        event: &UiEvent,
        declare: &mut bool,
        request: &mut Option<NativeDragRequest>,
    ) -> bool {
        let Some(drag) = self.collection_drag else {
            return false;
        };
        if !self.modal_allows(engine, drag.owner) || !drag.is_enabled(engine) {
            self.finish_collection_drag(engine, drag, None);
            return false;
        }
        if drag.touch.is_some()
            && let UiEvent::Pointer(pointer) = event
            && pointer.properties.id != drag.pointer
        {
            *declare = false;
            return true;
        }
        match event {
            UiEvent::Focus(false) => {
                self.finish_collection_drag(engine, drag, None);
                false
            }
            UiEvent::Key(key)
                if key.phase == KeyPhase::Down
                    && key.key == "Escape"
                    && (drag.started || drag.touch.is_some()) =>
            {
                self.finish_collection_drag(engine, drag, None);
                true
            }
            UiEvent::Pointer(pointer) if pointer.properties.id == drag.pointer => {
                let touch = drag.touch.is_some();
                if touch
                    && (!pointer.position.x.is_finite()
                        || !pointer.position.y.is_finite()
                        || pointer.phase == PointerPhase::Leave)
                {
                    self.finish_collection_drag(engine, drag, None);
                    self.pointer_position = None;
                    self.hovered = None;
                    return true;
                }
                match pointer.phase {
                    PointerPhase::Down if pointer.button == Some(PointerButton::Primary) => {
                        self.finish_collection_drag(engine, drag, None);
                        false
                    }
                    PointerPhase::Up if pointer.button == Some(PointerButton::Primary) => {
                        let tapped = !drag.started
                            && matches!(
                                drag.touch,
                                Some(TouchDrag::Holding { .. } | TouchDrag::Ready)
                            )
                            && self.touch_source_is_current(engine, drag);
                        if tapped {
                            // Transfer an unmoved touch to the normal row click.
                            self.collection_drag = None;
                            self.pressed = Some(drag.source);
                            false
                        } else {
                            self.finish_collection_drag(engine, drag, Some(pointer.position));
                            drag.started || touch
                        }
                    }
                    PointerPhase::Cancel => {
                        self.finish_collection_drag(engine, drag, None);
                        self.pointer_position = None;
                        self.hovered = None;
                        drag.started || touch
                    }
                    PointerPhase::Leave if drag.started => {
                        self.pointer_position = None;
                        if drag.is_value() {
                            *declare = engine.set_drag_over(None);
                        } else if drag.body.is_none() {
                            engine.queue_collection_event(
                                drag.owner,
                                CollectionEvent::ReorderMoved(None),
                            );
                        } else {
                            *declare = false;
                        }
                        true
                    }
                    PointerPhase::Enter | PointerPhase::Move if pointer.buttons == 0 => {
                        self.finish_collection_drag(engine, drag, None);
                        if drag.started {
                            self.pointer_position = Some((pointer.position.x, pointer.position.y));
                            self.hovered = self.hit(engine, pointer.position.x, pointer.position.y);
                        }
                        drag.started || touch
                    }
                    PointerPhase::Enter | PointerPhase::Move => {
                        if touch
                            && self.collection_touch_move(engine, drag, pointer.position, declare)
                        {
                            return true;
                        }
                        let already_started = drag.started;
                        if !drag.started {
                            let point = pointer.position;
                            if (point.x - drag.origin.x).hypot(point.y - drag.origin.y) < DRAG_START
                            {
                                return touch;
                            }
                            if touch && !self.touch_source_is_current(engine, drag) {
                                self.finish_collection_drag(engine, drag, None);
                                return true;
                            }
                            if drag.kind == DragKind::Native {
                                self.collection_drag = None;
                                let Some(mut native) = engine.begin_native_drag(drag.owner) else {
                                    return false;
                                };
                                native.preview = self
                                    .backend_id(drag.source)
                                    .and_then(|id| self.visible_bounds(id))
                                    .map(|bounds| NativeDragPreview {
                                        bounds: bounds.map(|edge| edge.round() as i32),
                                        grab: [
                                            drag.origin.x.round() as i32,
                                            drag.origin.y.round() as i32,
                                        ],
                                    });
                                *request = Some(native);
                                self.pressed = None;
                                self.hovered = None;
                                self.pointer_position = Some((point.x, point.y));
                                self.reset_activation_click();
                                return true;
                            }
                            if !self.begin_collection_drag(engine, drag) {
                                return false;
                            }
                        }
                        self.pointer_position = Some((pointer.position.x, pointer.position.y));
                        if drag.is_value() {
                            if already_started || drag.kind == DragKind::Element {
                                let changed = self.retarget_value_drag(engine);
                                *declare = !already_started || changed;
                            }
                        } else if drag.body.is_none() {
                            let position =
                                self.collection_position(engine, drag.owner, pointer.position);
                            engine.queue_collection_event(
                                drag.owner,
                                CollectionEvent::ReorderMoved(position),
                            );
                        } else if already_started {
                            *declare = false;
                        }
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
}
