//! Read-only paragraph selection uses the exact shaped layouts used for painting.
use super::*;
use plico::{SelectedText, SelectionCopyMode};
use plico_renderer::{ClipboardRequest, Point, PointerId, PointerType};
use std::{cell::Cell, ops::Range, time::Duration};
use unicode_segmentation::UnicodeSegmentation;

mod edge_scroll;
mod keyboard;
pub(super) mod link;
mod menu;
mod refresh;
pub(crate) use menu::MenuTarget;

#[cfg(test)]
#[path = "selection/point_profile.rs"]
mod point_profile;

struct Paragraph {
    entity: Entity,
    node: NodeId,
    placed_index: usize,
    group: Entity,
    group_index: usize,
    text: Arc<str>,
    width: f32,
    layout: plico_renderer::paragraph::ParagraphLayout,
    visual_carets: std::cell::OnceCell<Box<plico_renderer::paragraph::VisualCarets>>,
    painted_range: Cell<Option<(usize, usize)>>,
}

impl Paragraph {
    fn highlight_rects(
        &self,
        range: Range<usize>,
        current: &[[f32; 4]],
        builds: &mut usize,
    ) -> Option<Arc<[[f32; 4]]>> {
        let endpoints = (range.start, range.end);
        if self.painted_range.get() == Some(endpoints) && !current.is_empty() {
            return None;
        }

        // The placed node and its Taffy paint own these rectangles. An empty
        // snapshot can mean cleared or replaced paint, so regenerate on demand.
        *builds += 1;
        let rects: Arc<[[f32; 4]]> = self.layout.selection_rects(range).into();
        self.painted_range.set(Some(endpoints));
        (current != rects.as_ref()).then_some(rects)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Endpoint {
    entity: Entity,
    byte: usize,
}
struct Press {
    entity: Entity,
    pointer: PointerId,
    pointer_type: PointerType,
    position: Point,
    time: Duration,
    count: u8,
}
#[derive(Default)]
struct SelectionGroup {
    document_order: Vec<usize>,
    // Only needed if more than one selection group is present. The flat
    // paragraph array already carries paint order for the one-group case.
    paint_order: Vec<usize>,
}

#[derive(Default)]
pub(super) struct TextSelection {
    paragraphs: Vec<Paragraph>,
    paragraph_indices: HashMap<Entity, usize>,
    layout_generation: usize,
    groups: HashMap<Entity, SelectionGroup>,
    highlighted: HashMap<NodeId, bool>,
    anchor: Option<Endpoint>,
    head: Option<Endpoint>,
    dragging: bool,
    edge_drag: Option<edge_scroll::Drag>,
    keyboard: keyboard::Navigation,
    last_press: Option<Press>,
    click_settings: plico_renderer::MultiClickSettings,
    unit: u8,
    start: Option<(Endpoint, Endpoint)>,
    pub(super) hovered: bool,
    menus: menu::Menus,
    links: link::Links,
}

impl TextSelection {
    fn paragraph(&self, entity: Entity) -> Option<&Paragraph> {
        self.paragraph_indices
            .get(&entity)
            .map(|&index| &self.paragraphs[index])
    }

    fn ordered_endpoints(&self) -> Option<((usize, usize), (usize, usize))> {
        let locate = |point: Endpoint| {
            self.paragraph_indices
                .get(&point.entity)
                .map(|&index| (index, point.byte))
        };
        let anchor = locate(self.anchor?)?;
        let head = locate(self.head?)?;
        let a = &self.paragraphs[anchor.0];
        let h = &self.paragraphs[head.0];
        if a.group != h.group {
            return None;
        }
        if (a.group_index, anchor.1) <= (h.group_index, head.1) {
            Some((anchor, head))
        } else {
            Some((head, anchor))
        }
    }

    fn group_paragraphs(&self, group: Entity) -> impl DoubleEndedIterator<Item = &Paragraph> {
        self.groups
            .get(&group)
            .into_iter()
            .flat_map(|group| &group.document_order)
            .map(|&index| &self.paragraphs[index])
    }

    fn ranges(&self) -> impl Iterator<Item = (&Paragraph, Range<usize>)> {
        let paragraphs = &self.paragraphs;
        self.ordered_endpoints()
            .into_iter()
            .flat_map(move |((first, start), (last, end))| {
                let a = &paragraphs[first];
                let b = &paragraphs[last];
                self.groups[&a.group].document_order[a.group_index..=b.group_index]
                    .iter()
                    .map(move |&index| {
                        let paragraph = &paragraphs[index];
                        let start = if index == first { start } else { 0 };
                        let end = if index == last {
                            end
                        } else {
                            paragraph.text.len()
                        };
                        (paragraph, start..end)
                    })
            })
    }

    fn contains(&self, point: Endpoint) -> bool {
        let Some((first, last)) = self.ordered_endpoints() else {
            return false;
        };
        self.paragraph_indices
            .get(&point.entity)
            .is_some_and(|&index| {
                let paragraph = &self.paragraphs[index];
                let a = &self.paragraphs[first.0];
                let b = &self.paragraphs[last.0];
                paragraph.group == a.group
                    && point.byte <= paragraph.text.len()
                    && ((a.group_index, first.1)..=(b.group_index, last.1))
                        .contains(&(paragraph.group_index, point.byte))
            })
    }
}

fn grapheme_floor(text: &str, byte: usize) -> usize {
    if byte >= text.len() {
        return text.len();
    }
    text.grapheme_indices(true)
        .take_while(|(i, _)| *i <= byte)
        .last()
        .map_or(0, |(i, _)| i)
}
// Unicode segmentation keeps combining text and emoji sequences intact. This
// is UAX #29 word segmentation, not dictionary-based CJK word inference.
fn unit_range(text: &str, byte: usize, unit: u8) -> Range<usize> {
    let byte = grapheme_floor(text, byte);
    let range = if unit == 3 {
        let start = text[..byte]
            .char_indices()
            .rev()
            .find(|(_, c)| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let end = text[byte..]
            .char_indices()
            .find(|(_, c)| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
            .map_or(text.len(), |(i, _)| byte + i);
        start..end
    } else {
        text.split_word_bound_indices()
            .find(|(start, word)| byte < start + word.len())
            .or_else(|| text.split_word_bound_indices().next_back())
            .map_or(0..0, |(start, word)| start..start + word.len())
    };
    let start = text
        .grapheme_indices(true)
        .take_while(|(i, _)| *i <= range.start)
        .last()
        .map_or(0, |(i, _)| i);
    let end = text
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .find(|i| *i >= range.end)
        .unwrap_or(text.len());
    start..end
}
/// Shared empty selection rects: `Arc::from([])` allocates a header on every
/// construction, and the no-selection path builds one per placed node per
/// refresh.
fn empty_rects() -> Arc<[[f32; 4]]> {
    static EMPTY: std::sync::OnceLock<Arc<[[f32; 4]]>> = std::sync::OnceLock::new();
    EMPTY.get_or_init(|| Vec::new().into()).clone()
}
impl Adapter {
    pub(super) fn set_multi_click_settings(
        &mut self,
        settings: plico_renderer::MultiClickSettings,
    ) {
        let settings = settings.normalized();
        if self.selection.click_settings != settings {
            self.selection.click_settings = settings;
            self.selection.last_press = None;
            self.input_pointers.clear_streak();
            self.reset_activation_click();
        }
    }
    pub(super) fn multi_click_settings(&self) -> plico_renderer::MultiClickSettings {
        self.selection.click_settings
    }

    fn selection_group(&self, engine: &Engine, id: NodeId) -> Option<Entity> {
        for placed in self.placed_chain(id) {
            let entity = self.reverse[&placed.node_id];
            let n = engine.node(entity)?;
            if n.style.disabled || n.style.selection_excluded || n.interactive() {
                return None;
            }
            if n.style.selectable {
                return Some(entity);
            }
        }
        None
    }
    pub(super) fn selection_paragraphs_need_refresh(
        &self,
        engine: &Engine,
        geometry_changed: bool,
    ) -> bool {
        if self.selection_paragraphs_dirty {
            return true;
        }
        if self.selectable_nodes.is_empty() && self.selection.paragraphs.is_empty() {
            return false;
        }
        geometry_changed
            || self.paint_dirty.iter().any(|id| {
                self.reverse
                    .get(id)
                    .and_then(|e| engine.node(*e))
                    .is_none_or(|node| {
                        let caps = node.capabilities();
                        // Leaf editing/visual controls cannot change a read-only
                        // selection elsewhere. Containers and selectable text remain
                        // conservative because they can affect eligibility/geometry.
                        !node.children.is_empty()
                            || (caps.contains(Capabilities::TEXT_SELECT)
                                && !caps.contains(Capabilities::TEXT_EDIT))
                    })
            })
    }
    pub(super) fn refresh_selection_paragraphs(&mut self, engine: &Engine, tcx: &mut TextContext) {
        #[cfg(feature = "profiling")]
        let _span =
            tracing::trace_span!(target: "plico::layout", "backend.selection.paragraphs").entered();
        // No selectable owner and no previous selection to invalidate. Avoid
        // walking/shaping every label after unrelated paint-only changes.
        if self.selectable_nodes.is_empty()
            && self.selection.paragraphs.is_empty()
            && self.selection.anchor.is_none()
            && self.selection.head.is_none()
        {
            return;
        }
        let mut paragraphs = Vec::new();
        let mut paragraph_indices = HashMap::with_capacity(self.selection.paragraph_indices.len());
        let generation = tcx.cache_generation();
        let reuse_layouts = self.selection.layout_generation == generation;
        let mut selected_text_replaced = false;
        for (placed_index, p) in self.placed.iter().enumerate() {
            self.stats.selection_visits += 1;
            let entity = self.reverse[&p.node_id];
            if engine.node(entity).is_none_or(|n| {
                let caps = n.capabilities();
                !caps.contains(Capabilities::TEXT_SELECT) || caps.contains(Capabilities::TEXT_EDIT)
            }) || !self.modal_allows(engine, entity)
            {
                continue;
            }
            let (Some(group), Some(text)) = (
                self.selection_group(engine, p.node_id),
                p.paint.text.as_ref(),
            ) else {
                continue;
            };
            let width = p.content_size[0];
            if let Some(old) = self.selection.paragraph(entity)
                && (old.group != group
                    || (!Arc::ptr_eq(&old.text, text) && !text.starts_with(old.text.as_ref())))
            {
                selected_text_replaced |= self.selection.selects_paragraph(old);
            }
            // Layout can move untouched paragraphs without changing their
            // shaping. Dirty paint or a new font generation invalidates the
            // local geometry even when the string and width are unchanged.
            let previous = self
                .selection
                .paragraph_indices
                .get(&entity)
                .copied()
                .filter(|_| reuse_layouts && !self.scene_dirty_nodes.contains(&p.node_id))
                .and_then(|index| {
                    let old = &mut self.selection.paragraphs[index];
                    (old.node == p.node_id && old.width == width && Arc::ptr_eq(&old.text, text))
                        .then_some(old)
                });
            let (layout, visual_carets, painted_range) = if let Some(old) = previous {
                (
                    old.layout.clone(),
                    std::mem::take(&mut old.visual_carets),
                    old.painted_range.get(),
                )
            } else {
                let Some(layout) = plico_renderer::scene::layout_node_paragraph(tcx, p) else {
                    continue;
                };
                (layout, std::cell::OnceCell::new(), None)
            };
            paragraph_indices.insert(entity, paragraphs.len());
            paragraphs.push(Paragraph {
                entity,
                node: p.node_id,
                placed_index,
                group,
                group_index: 0,
                text: text.clone(),
                width,
                layout,
                visual_carets,
                painted_range: Cell::new(painted_range),
            });
        }
        // Layout placement is in paint order. Like MyGO's collectSelectable,
        // number paragraphs in declaration order for document operations.
        let mut groups = HashMap::<Entity, SelectionGroup>::new();
        if !paragraphs.is_empty() {
            let mut pending = vec![engine.root()];
            while let Some(entity) = pending.pop() {
                if let Some(&index) = paragraph_indices.get(&entity) {
                    let paragraph = &mut paragraphs[index];
                    let group = &mut groups.entry(paragraph.group).or_default().document_order;
                    paragraph.group_index = group.len();
                    group.push(index);
                }
                if let Some(node) = engine.node(entity) {
                    pending.extend(node.children.iter().rev().copied());
                }
            }
        }
        if groups.len() > 1 {
            for (index, paragraph) in paragraphs.iter().enumerate() {
                if let Some(group) = groups.get_mut(&paragraph.group) {
                    group.paint_order.push(index);
                }
            }
        }
        let valid = [self.selection.anchor, self.selection.head]
            .into_iter()
            .flatten()
            .all(|end| {
                paragraph_indices.get(&end.entity).is_some_and(|&index| {
                    let p = &paragraphs[index];
                    p.text.is_char_boundary(end.byte)
                        && grapheme_floor(&p.text, end.byte) == end.byte
                        && self.selection.paragraph(p.entity).is_none_or(|old| {
                            p.group == old.group && p.text.starts_with(old.text.as_ref())
                        })
                })
            });
        if !valid || selected_text_replaced {
            self.selection.clear_invalid_selection();
        }
        self.selection.paragraphs = paragraphs;
        self.selection.paragraph_indices = paragraph_indices;
        self.selection.layout_generation = generation;
        self.selection.groups = groups;
    }

    pub(super) fn refresh_selection_rects(&mut self, engine: &Engine) {
        #[cfg(feature = "profiling")]
        let _span =
            tracing::trace_span!(target: "plico::layout", "backend.selection.rects").entered();
        let focus = self.inline_link_focus_range(engine);
        // Only selected paragraphs can acquire a highlight. Keep the IDs of
        // prior highlights so we can also clear paint that fell out of range.
        let mut highlighted = std::mem::take(&mut self.selection.highlighted);
        let mut focused = focus.and_then(|(entity, start, end)| {
            let paragraph = self.selection.paragraph(entity)?;
            Some((paragraph, start..end))
        });
        let mut ranges = self
            .selection
            .ranges()
            .filter(|(_, range)| focus.is_none() || !range.is_empty());
        while let Some((paragraph, range)) = ranges.next().or_else(|| focused.take()) {
            if focused
                .as_ref()
                .is_some_and(|(link, _)| link.node == paragraph.node)
            {
                focused = None;
            }
            let Some(&index) = self.placed_indices.get(&paragraph.node) else {
                continue;
            };
            let p = &mut self.placed[index];
            if let Some(rects) = paragraph.highlight_rects(
                range,
                &p.paint.selection_rects,
                &mut self.stats.selection_rect_builds,
            ) {
                self.tree
                    .get_node_context_mut(p.node_id)
                    .unwrap()
                    .selection_rects = rects.clone();
                p.paint.selection_rects = rects;
                self.scene_dirty_nodes.insert(p.node_id);
                self.stats.paint_writes += 1;
            }
            if !p.paint.selection_rects.is_empty() {
                highlighted.insert(p.node_id, true);
            }
        }
        drop(ranges);
        highlighted.retain(|&id, current| {
            if std::mem::take(current) {
                return true;
            }
            if let Some(paint) = self.tree.get_node_context_mut(id) {
                paint.selection_rects = empty_rects();
            }
            if let Some(&index) = self.placed_indices.get(&id) {
                let p = &mut self.placed[index];
                if !p.paint.selection_rects.is_empty() {
                    p.paint.selection_rects = empty_rects();
                    self.scene_dirty_nodes.insert(id);
                    self.stats.paint_writes += 1;
                }
            }
            false
        });
        self.selection.highlighted = highlighted;
    }

    /// Plain displayed text, with paragraph separators; never Markdown syntax.
    pub fn selected_text(&self) -> Option<String> {
        let parts: Vec<_> = self
            .selection
            .ranges()
            .map(|(paragraph, range)| &paragraph.text[range])
            .collect();
        let text = parts.join("\n\n");
        (!text.is_empty()).then_some(text)
    }
    fn selection_owner(&self) -> Option<Entity> {
        let anchor = self.selection.anchor?;
        self.selection.paragraph(anchor.entity).map(|p| p.group)
    }

    fn select_all_text(&mut self, owner: Entity) {
        self.selection.keyboard = keyboard::Navigation::default();
        let mut paragraphs = self.selection.group_paragraphs(owner);
        if let Some(first) = paragraphs.next() {
            let last = paragraphs.next_back().unwrap_or(first);
            let anchor = Some(Endpoint {
                entity: first.entity,
                byte: 0,
            });
            let head = Some(Endpoint {
                entity: last.entity,
                byte: last.text.len(),
            });
            drop(paragraphs);
            self.selection_dirty |= (self.selection.anchor, self.selection.head) != (anchor, head);
            self.selection.anchor = anchor;
            self.selection.head = head;
        }
    }

    fn copy_selection(&self, engine: &Engine, mode: SelectionCopyMode) -> Option<ClipboardRequest> {
        let group = self.selection_owner();
        if let Some(group) = group
            && let Some(copy) = engine.selection_copy(group)
        {
            let parts: Vec<_> = self
                .selection
                .ranges()
                .filter(|(p, range)| p.group == group && !range.is_empty())
                .map(|(p, range)| SelectedText {
                    index: p.group_index,
                    text: &p.text,
                    range,
                })
                .collect();
            if let Some(content) = copy(&parts, mode) {
                return Some(ClipboardRequest::WriteContent(Box::new(content)));
            }
        }
        self.selected_text().map(ClipboardRequest::Write)
    }

    fn selection_point(&self, engine: &Engine, point: Point, dragging: bool) -> Option<Endpoint> {
        let paragraphs = &self.selection.paragraphs;
        let scoped = if dragging {
            let owner = self.selection_owner()?;
            let group = self.selection.groups.get(&owner)?;
            (self.selection.groups.len() > 1).then_some(group.paint_order.as_slice())
        } else {
            None
        };
        let distance_to = |[left, top, right, bottom]: [f32; 4]| {
            (point.y - f64::from(top)).min(0.).abs()
                + (point.y - f64::from(bottom)).max(0.)
                + (point.x - f64::from(left)).min(0.).abs()
                + (point.x - f64::from(right)).max(0.)
        };
        let mut best = None;
        let mut distance = f64::INFINITY;
        let mut parent_clip = None;
        let len = scoped.map_or(paragraphs.len(), <[usize]>::len);
        for index in (0..len).rev() {
            let para = &paragraphs[scoped.map_or(index, |order| order[index])];
            // Pure scrolling preserves placed slots. Check the identity so
            // input can also run safely around a topology rebuild.
            let Some(node) = self
                .placed
                .get(para.placed_index)
                .filter(|node| node.node_id == para.node)
                .or_else(|| {
                    self.placed_indices
                        .get(&para.node)
                        .map(|&index| &self.placed[index])
                })
            else {
                continue;
            };
            let untransformed = node.world_transform == kurbo::Affine::IDENTITY;
            let [left, top, right, bottom] = node.rect.map(f64::from);
            let can_contain = !untransformed
                || (point.x >= left && point.x < right && point.y >= top && point.y < bottom);
            let inside = can_contain && self.visual_contains_node(node, point.x, point.y);
            if !inside
                && (!dragging
                    || distance_to(if untransformed {
                        node.rect
                    } else {
                        crate::presentation::node_visual_bounds(node)
                    }) >= distance)
            {
                continue;
            }
            if !self.modal_allows(engine, para.entity) {
                continue;
            }
            // Clipping only shrinks that visual box, so a paragraph rejected
            // by its raw distance cannot become a better fallback.
            let Some(bounds) = self.visible_bounds_with_parent_clip(node, &mut parent_clip) else {
                continue;
            };
            let d = if inside { 0. } else { distance_to(bounds) };
            if d >= distance {
                continue;
            }
            let local = self.layout_point(para.node, point.x, point.y)?;
            best = Some((
                para,
                local.x as f32 - node.content_origin[0],
                local.y as f32 - node.content_origin[1],
            ));
            if d == 0. {
                break;
            }
            distance = d;
        }
        best.map(|(paragraph, x, y)| Endpoint {
            entity: paragraph.entity,
            byte: grapheme_floor(&paragraph.text, paragraph.layout.hit_test(x, y)),
        })
    }
    fn selection_unit(&self, point: Endpoint, unit: u8) -> (Endpoint, Endpoint) {
        let range = self
            .selection
            .paragraph(point.entity)
            .map(|p| unit_range(&p.text, point.byte, unit))
            .unwrap_or(point.byte..point.byte);
        (
            Endpoint {
                byte: range.start,
                ..point
            },
            Endpoint {
                byte: range.end,
                ..point
            },
        )
    }
    fn endpoint_order(&self, point: Endpoint) -> (usize, usize) {
        (
            self.selection
                .paragraph(point.entity)
                .map_or(0, |paragraph| paragraph.group_index),
            point.byte,
        )
    }
    fn drag_selection(&mut self, point: Endpoint) {
        if self.selection.unit > 1
            && let Some((start, end)) = self.selection.start
        {
            let (a, b) = self.selection_unit(point, self.selection.unit);
            if self.endpoint_order(point) < self.endpoint_order(start) {
                self.selection.anchor = Some(end);
                self.selection.head = Some(a);
            } else {
                self.selection.anchor = Some(start);
                self.selection.head = Some(if self.endpoint_order(b) < self.endpoint_order(end) {
                    end
                } else {
                    b
                });
            }
        } else {
            self.selection.head = Some(point);
        }
    }
    pub(super) fn selection_event(
        &mut self,
        engine: &mut Engine,
        event: &UiEvent,
    ) -> Option<EventResponse> {
        let old_selection = (self.selection.anchor, self.selection.head);
        let mut handled = false;
        let mut clipboard = None;
        match event {
            UiEvent::Pointer(p) => {
                let hit = self.hit(engine, p.position.x, p.position.y);
                let point = self.selection_point(engine, p.position, self.selection.dragging);
                self.selection.hovered = point.is_some() && hit.is_none();
                let link = point
                    .filter(|_| hit.is_none())
                    .and_then(|point| self.link_at(engine, point.entity, p.position));
                self.selection.links.hovered = link;
                if self
                    .selection
                    .links
                    .press
                    .is_some_and(|(_, from, pointer)| {
                        pointer == p.properties.id
                            && (p.position.x - from.x).hypot(p.position.y - from.y) >= 4.
                    })
                {
                    self.selection.links.press = None;
                }
                if self.selection.dragging
                    && matches!(p.phase, PointerPhase::Move | PointerPhase::Up)
                    && self.selection.last_press.as_ref().is_some_and(|last| {
                        (last.position.x - p.position.x).powi(2)
                            + (last.position.y - p.position.y).powi(2)
                            > 16.
                    })
                {
                    self.selection.last_press = None;
                }
                match p.phase {
                    PointerPhase::Down if p.button == Some(PointerButton::Primary) => {
                        self.selection.keyboard = keyboard::Navigation::default();
                        self.selection.menus.cancel_press();
                        self.selection.links.press = None;
                        if let Some(point) = point.filter(|_| hit.is_none()) {
                            let same_group = self.selection.anchor.is_some_and(|a| {
                                let group = |entity| {
                                    self.selection
                                        .paragraphs
                                        .iter()
                                        .find(|p| p.entity == entity)
                                        .map(|p| p.group)
                                };
                                group(a.entity) == group(point.entity)
                            });
                            if !p.modifiers.shift() || !same_group {
                                self.selection.anchor = Some(point);
                            }
                            self.selection.head = Some(point);
                            let count = if p.modifiers.shift() {
                                1
                            } else {
                                self.selection
                                    .last_press
                                    .as_ref()
                                    .filter(|last| {
                                        last.entity == point.entity
                                            && last.pointer == p.properties.id
                                            && last.pointer_type == p.properties.pointer_type
                                            && engine.time().now.checked_sub(last.time).is_some_and(
                                                |elapsed| {
                                                    self.selection.click_settings.accepts(
                                                        last.position,
                                                        p.position,
                                                        elapsed,
                                                    )
                                                },
                                            )
                                    })
                                    .map_or(1, |last| (last.count + 1).min(3))
                            };
                            self.selection.last_press = (!p.modifiers.shift()).then_some(Press {
                                entity: point.entity,
                                pointer: p.properties.id,
                                pointer_type: p.properties.pointer_type,
                                position: p.position,
                                time: engine.time().now,
                                count,
                            });
                            if count == 1 && p.modifiers.is_empty() {
                                self.selection.links.press =
                                    link.map(|link| (link, p.position, p.properties.id));
                            }
                            self.selection.unit = count;
                            if count > 1 {
                                let (a, b) = self.selection_unit(point, count);
                                self.selection.anchor = Some(a);
                                self.selection.head = Some(b);
                            }
                            self.selection.start = self.selection.anchor.zip(self.selection.head);
                            self.selection.dragging = true;
                            self.selection.edge_drag = Some(edge_scroll::Drag {
                                paragraph: point.entity,
                                pointer: p.properties.id,
                                position: p.position,
                                last_tick: engine.time().now,
                            });
                            if let Some((buffer, _)) = self.focused.and_then(|e| engine.input(e)) {
                                buffer.edit(plico::InputEdit::ClearPreedit);
                            }
                            self.focused = None;
                            self.pressed = None;
                            handled = true;
                        } else {
                            // Let the pointer event continue to its target, but
                            // invalidate highlights even if no backend node changes.
                            self.selection_dirty |=
                                self.selection.anchor.is_some() || self.selection.head.is_some();
                            self.selection.anchor = None;
                            self.selection.head = None;
                            self.selection.dragging = false;
                            self.selection.last_press = None;
                            self.selection.start = None;
                        }
                    }
                    PointerPhase::Move if self.selection.dragging => {
                        let already_scrolling = self.text_selection_scroll_pending(engine);
                        if let Some(drag) = &mut self.selection.edge_drag
                            && drag.pointer == p.properties.id
                        {
                            drag.position = p.position;
                            if !already_scrolling {
                                drag.last_tick = engine.time().now;
                            }
                        }
                        if let Some(point) = point {
                            self.drag_selection(point);
                        }
                        handled = true;
                    }
                    PointerPhase::Up
                        if self.selection.dragging && p.button == Some(PointerButton::Primary) =>
                    {
                        if let Some(point) = point {
                            self.drag_selection(point);
                        }
                        if let Some((pressed, _, pointer)) = self.selection.links.press.take()
                            && pointer == p.properties.id
                            && link == Some(pressed)
                            && self.selection.anchor == self.selection.head
                        {
                            self.activate_inline_link(engine, pressed);
                        }
                        self.selection.dragging = false;
                        handled = true;
                    }
                    PointerPhase::Cancel => {
                        self.selection.links.press = None;
                        self.selection.menus.cancel_press();
                        self.selection.dragging = false;
                        self.selection.last_press = None;
                        self.selection.start = None;
                    }
                    PointerPhase::Leave => {
                        self.selection.links.press = None;
                        self.selection.links.hovered = None;
                        self.selection.menus.cancel_press();
                        self.selection.hovered = false;
                    }
                    _ => {}
                }
            }
            UiEvent::Key(k)
                if k.phase == KeyPhase::Down
                    && k.key == "Enter"
                    && k.modifiers.is_empty()
                    && !k.repeat
                    && self.activate_focused_inline_link(engine) =>
            {
                handled = true;
            }
            UiEvent::Key(k)
                if k.phase == KeyPhase::Down
                    && ((k.key == "ContextMenu" && k.modifiers.is_empty())
                        || (k.key == "F10" && k.modifiers == plico::Modifiers::SHIFT)) =>
            {
                handled = self.selection_menu_at_caret(engine);
            }
            UiEvent::Key(k) if k.phase == KeyPhase::Down && self.selection.anchor.is_some() => {
                if k.modifiers.primary_shortcut() && matches!(k.key.as_str(), "c" | "C") {
                    let mode = if k.modifiers.shift() {
                        SelectionCopyMode::Source
                    } else {
                        SelectionCopyMode::Display
                    };
                    clipboard = self.copy_selection(engine, mode);
                    handled = true;
                } else if k.modifiers.primary_shortcut() && matches!(k.key.as_str(), "a" | "A") {
                    if let Some(owner) = self.selection_owner() {
                        self.select_all_text(owner);
                    }
                    handled = true;
                } else if k.key == "Escape" {
                    self.selection.anchor = None;
                    self.selection.head = None;
                    self.selection.keyboard = keyboard::Navigation::default();
                    handled = true;
                } else {
                    handled = self.navigate_text_selection(engine, k);
                }
            }
            UiEvent::Focus(false) => {
                self.selection.links.press = None;
                self.selection.links.hovered = None;
                self.selection.menus.cancel_press();
                self.selection.dragging = false;
                self.selection.last_press = None;
                self.selection.start = None;
                self.selection.keyboard = keyboard::Navigation::default();
            }
            _ => {}
        }
        self.selection_dirty |= old_selection != (self.selection.anchor, self.selection.head);
        if !self.selection.dragging {
            self.selection.edge_drag = None;
        }
        handled.then_some(EventResponse {
            handled: true,
            request_redraw: true,
            consume_key_text: true,
            text_input: Some(false),
            clipboard,
            ..EventResponse::IGNORED
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico::prelude::*;
    use plico::{VirtualClock, widgets::text};
    use plico_renderer::{FrameSource, Modifiers, PointerEvent, PointerProperties};
    struct Demo;
    impl HostView for Demo {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).selectable(true).children(|cx| {
                text(cx, "one two three\nsecond line").font_size(20);
            });
        }
    }
    fn setup() -> (Source<Demo>, VirtualClock, TextContext) {
        let clock = VirtualClock::default();
        let mut source = Source::with_clock(Demo, clock.clone());
        let mut text = TextContext::new();
        source.build_frame(&mut text, 400, 160);
        assert_eq!(source.adapter.selection.paragraphs.len(), 1);
        (source, clock, text)
    }

    #[test]
    fn sibling_clip_reuse_matches_individual_bounds_with_transforms() {
        struct Clipped;
        impl HostView for Clipped {
            #[component]
            fn show(&mut self, cx: &mut UiContext) {
                column(cx)
                    .width(120)
                    .height(45)
                    .scroll_y(true)
                    .translate(13., 7.)
                    + |cx| {
                        text(cx, "visible").height(24).shrink(0.);
                        text(cx, "partly visible").height(24).shrink(0.);
                        text(cx, "outside").height(24).shrink(0.);
                    };
                column(cx).width(120).height(35).clip(true)
                    + |cx| {
                        text(cx, "other parent").height(24).shrink(0.);
                    };
            }
        }
        let mut source = Source::new(Clipped);
        source.build_frame(&mut TextContext::new(), 400, 160);
        let mut parent_clip = None;
        let mut checked = 0;
        for node in source
            .placed_nodes()
            .iter()
            .filter(|node| node.paint.text.is_some())
        {
            let expected = source.adapter.visible_bounds(node.node_id);
            assert_eq!(
                source
                    .adapter
                    .visible_bounds_with_parent_clip(node, &mut parent_clip),
                expected
            );
            assert_eq!(
                expected.is_none(),
                node.paint.text.as_deref() == Some("outside")
            );
            checked += 1;
        }
        assert_eq!(checked, 4);
    }

    #[test]
    fn refreshing_paragraphs_keeps_untouched_carets_until_font_generation_changes() {
        struct Document(&'static str);
        impl HostView for Document {
            #[component]
            fn show(&mut self, cx: &mut UiContext) {
                column(cx).selectable(true)
                    + |cx| {
                        text(cx, "stable").width(160);
                        text(cx, self.0).width(160);
                    };
            }
        }
        let mut source = Source::new(Document("before"));
        let mut tcx = TextContext::new();
        source.build_frame(&mut tcx, 300, 160);
        for paragraph in &source.adapter.selection.paragraphs {
            let carets =
                plico_renderer::paragraph::VisualCarets::new(&paragraph.layout, &paragraph.text);
            assert!(paragraph.visual_carets.set(Box::new(carets)).is_ok());
        }
        source.update(|doc| doc.0 = "after");
        source.build_frame(&mut tcx, 300, 160);
        let paragraphs = &source.adapter.selection.paragraphs;
        assert!(paragraphs[0].visual_carets.get().is_some());
        assert_eq!(paragraphs[1].text.as_ref(), "after");
        assert!(paragraphs[1].visual_carets.get().is_none());

        tcx.clear_caches();
        source.build_frame(&mut tcx, 300, 160);
        assert!(
            source.adapter.selection.paragraphs[0]
                .visual_carets
                .get()
                .is_none()
        );
    }

    #[test]
    fn document_order_is_independent_of_paint_order() {
        struct Document;
        impl HostView for Document {
            #[component]
            fn show(&mut self, cx: &mut UiContext) {
                column(cx).selectable(true)
                    + |cx| {
                        text(cx, "first");
                        text(cx, "second");
                        column(cx).selectable(true)
                            + |cx| {
                                text(cx, "nested scope");
                            };
                    };
            }
        }
        let mut source = Source::new(Document);
        let mut text = TextContext::new();
        source.build_frame(&mut text, 400, 160);
        let first = &source.adapter.selection.paragraphs[0];
        let first_id = first.node;
        let first_entity = first.entity;
        let owner = first.group;
        let second = &source.adapter.selection.paragraphs[1];
        let first_rect = source.adapter.placed[first.placed_index].rect;
        let second_rect = source.adapter.placed[second.placed_index].rect;
        let first_paint = source.adapter.tree.get_node_context_mut(first_id).unwrap();
        first_paint.z_index = 1;
        first_paint.runtime_transform = Some([1., 0., 0., 1., 0., second_rect[1] - first_rect[1]]);
        let root = source.adapter.backend_id(source.engine.root()).unwrap();
        source.adapter.rebuild_placed(root);
        source
            .adapter
            .refresh_selection_paragraphs(&source.engine, &mut text);
        let paragraphs = &source.adapter.selection.paragraphs;
        assert_eq!(paragraphs[0].text.as_ref(), "second");
        assert_eq!(paragraphs[2].text.as_ref(), "first");
        let next = source.adapter.selection.neighbor(2, true).unwrap();
        assert_eq!(next.text.as_ref(), "second");
        source.adapter.select_all_text(owner);
        assert_eq!(source.selected_text().as_deref(), Some("first\n\nsecond"));
        let overlap = Point {
            x: f64::from(second_rect[0] + 2.),
            y: f64::from(second_rect[1] + 2.),
        };
        let hit = source
            .adapter
            .selection_point(&source.engine, overlap, true)
            .unwrap();
        assert_eq!(hit.entity, first_entity);
    }

    #[test]
    fn backward_selection_keeps_document_order_and_skips_nested_owner() {
        struct Grouped;
        impl HostView for Grouped {
            #[component]
            fn show(&mut self, cx: &mut UiContext) {
                column(cx).copy_selection(|parts, _| {
                    let [first, last] = parts else { return None };
                    assert_eq!((first.index, last.index), (0, 1));
                    assert_eq!(
                        (
                            &first.text[first.range.clone()],
                            &last.text[last.range.clone()]
                        ),
                        ("rst", "las")
                    );
                    Some(plico::ClipboardContent {
                        text: Some("two outer paragraphs".to_owned()),
                        ..Default::default()
                    })
                }) + |cx| {
                    text(cx, "first");
                    column(cx).selectable(true)
                        + |cx| {
                            text(cx, "inner");
                        };
                    text(cx, "last");
                };
            }
        }
        let mut source = Source::new(Grouped);
        let mut text = TextContext::new();
        source.build_frame(&mut text, 400, 160);
        let paragraphs = &source.adapter.selection.paragraphs;
        assert_eq!(paragraphs.len(), 3);
        let first = paragraphs[0].entity;
        let last = paragraphs[2].entity;
        source.adapter.selection.anchor = Some(Endpoint {
            entity: last,
            byte: 3,
        });
        source.adapter.selection.head = Some(Endpoint {
            entity: first,
            byte: 2,
        });
        source.adapter.selection_dirty = true;
        source.build_frame(&mut text, 400, 160);
        assert_eq!(source.selected_text().as_deref(), Some("rst\n\nlas"));
        assert!(!source.adapter.selection.contains(Endpoint {
            entity: source.adapter.selection.paragraphs[1].entity,
            byte: 0,
        }));
        let Some(ClipboardRequest::WriteContent(content)) = source
            .adapter
            .copy_selection(&source.engine, SelectionCopyMode::Display)
        else {
            panic!("expected formatted selection");
        };
        assert_eq!(content.text.as_deref(), Some("two outer paragraphs"));
        let highlighted: Vec<_> = source
            .placed_nodes()
            .iter()
            .filter(|node| !node.paint.selection_rects.is_empty())
            .filter_map(|node| node.paint.text.as_deref())
            .collect();
        assert_eq!(highlighted, ["first", "last"]);
        assert_eq!(source.adapter.selection.highlighted.len(), 2);
        assert_eq!(source.adapter.stats.selection_rect_builds, 2);

        // Only the first paragraph changes. The other selected paragraph keeps
        // its local rectangles even though the selection was extended backward.
        source.adapter.selection.head = Some(Endpoint {
            entity: first,
            byte: 1,
        });
        source.adapter.selection_dirty = true;
        source.build_frame(&mut text, 400, 160);
        assert_eq!(source.selected_text().as_deref(), Some("irst\n\nlas"));
        assert_eq!(source.adapter.stats.selection_rect_builds, 1);

        let anchor = source.adapter.selection.anchor.take();
        let head = source.adapter.selection.head.take();
        source.adapter.selection_dirty = true;
        source.build_frame(&mut text, 400, 160);
        assert!(
            source
                .placed_nodes()
                .iter()
                .all(|node| node.paint.selection_rects.is_empty())
        );
        assert!(source.adapter.selection.highlighted.is_empty());
        source.adapter.selection.anchor = anchor;
        source.adapter.selection.head = head;
        source.adapter.selection_dirty = true;
        source.build_frame(&mut text, 400, 160);
        assert_eq!(source.adapter.stats.selection_rect_builds, 2);

        // A layout rebuild drops the old paragraph geometry cache.
        source.build_frame(&mut text, 350, 160);
        assert_eq!(source.adapter.stats.selection_rect_builds, 2);
    }
    fn point(source: &Source<Demo>, byte: usize) -> Point {
        let para = &source.adapter.selection.paragraphs[0];
        let node = &source.adapter.placed
            [source.adapter.placed_indices[&source.adapter.nodes[&para.entity].id]];
        let rect = para.layout.caret_rect(byte).unwrap();
        Point {
            x: f64::from(node.content_origin[0] + rect[0]) + 0.1,
            y: f64::from(node.content_origin[1] + (rect[1] + rect[3]) * 0.5),
        }
    }
    fn pointer(source: &mut Source<Demo>, phase: PointerPhase, position: Point) {
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(phase != PointerPhase::Up),
            modifiers: Modifiers::empty(),
            properties: PointerProperties::default(),
        }));
    }
    fn click(source: &mut Source<Demo>, at: Point) {
        pointer(source, PointerPhase::Down, at);
        pointer(source, PointerPhase::Up, at);
    }
    #[test]
    fn host_interval_uses_virtual_time_and_updates_reset_only_the_click_streak() {
        let (mut source, clock, _) = setup();
        let at = point(&source, 5);
        click(&mut source, at);
        clock.advance(Duration::from_millis(750)).unwrap();
        click(&mut source, at);
        assert!(
            source.adapter.selected_text().is_none(),
            "portable threshold is 500ms"
        );
        source.set_multi_click_settings(plico_renderer::MultiClickSettings {
            interval: Duration::from_secs(1),
            ..Default::default()
        });
        click(&mut source, at);
        clock.advance(Duration::from_millis(750)).unwrap();
        click(&mut source, at);
        assert_eq!(source.adapter.selected_text().as_deref(), Some("two"));
        source.set_multi_click_settings(plico_renderer::MultiClickSettings {
            interval: Duration::from_millis(100),
            ..Default::default()
        });
        assert_eq!(
            source.adapter.selected_text().as_deref(),
            Some("two"),
            "settings do not clear visible selection"
        );
        click(&mut source, at);
        clock.advance(Duration::from_millis(150)).unwrap();
        click(&mut source, at);
        assert!(
            source.adapter.selected_text().is_none(),
            "slow pair no longer selects a word"
        );
    }

    #[test]
    fn repeated_clicks_select_words_then_paragraphs_and_use_virtual_time() {
        let (mut source, clock, mut text) = setup();
        let at = point(&source, 5);
        click(&mut source, at);
        assert!(source.adapter.selected_text().is_none());
        clock.advance(Duration::from_millis(100)).unwrap();
        click(&mut source, at);
        assert_eq!(source.adapter.selected_text().as_deref(), Some("two"));
        source.build_frame(&mut text, 400, 160);
        assert!(
            source
                .adapter
                .placed
                .iter()
                .any(|n| !n.paint.selection_rects.is_empty())
        );
        clock.advance(Duration::from_millis(100)).unwrap();
        click(&mut source, at);
        assert_eq!(
            source.adapter.selected_text().as_deref(),
            Some("one two three")
        );
        clock.advance(Duration::from_millis(600)).unwrap();
        click(&mut source, at);
        assert!(source.adapter.selected_text().is_none());
    }
    #[test]
    fn double_click_drag_keeps_the_initial_word_when_reversing_direction() {
        let (mut source, clock, _) = setup();
        let at = point(&source, 5);
        click(&mut source, at);
        clock.advance(Duration::from_millis(100)).unwrap();
        pointer(&mut source, PointerPhase::Down, at);
        // A slot hint from before reindexing must fall back to the node ID.
        source.adapter.selection.paragraphs[0].placed_index = 0;
        let end = point(&source, 10);
        pointer(&mut source, PointerPhase::Move, end);
        assert_eq!(source.adapter.selected_text().as_deref(), Some("two three"));
        let start = point(&source, 1);
        pointer(&mut source, PointerPhase::Move, start);
        pointer(&mut source, PointerPhase::Up, start);
        assert_eq!(source.adapter.selected_text().as_deref(), Some("one two"));
    }
    #[test]
    fn moving_to_another_word_and_cancelling_reset_the_click_sequence() {
        let (mut source, clock, _) = setup();
        let two = point(&source, 5);
        click(&mut source, two);
        clock.advance(Duration::from_millis(100)).unwrap();
        let one = point(&source, 1);
        click(&mut source, one);
        assert!(source.adapter.selected_text().is_none());
        clock.advance(Duration::from_millis(100)).unwrap();
        click(&mut source, one);
        assert_eq!(source.adapter.selected_text().as_deref(), Some("one"));
        pointer(&mut source, PointerPhase::Cancel, one);
        clock.advance(Duration::from_millis(100)).unwrap();
        click(&mut source, one);
        assert!(source.adapter.selected_text().is_none());
    }
    #[test]
    fn read_only_text_context_menu_writes_plain_text_when_no_provider_is_declared() {
        use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectResult};

        let (mut source, clock, _) = setup();
        let at = point(&source, 5);
        click(&mut source, at);
        clock.advance(Duration::from_millis(80)).unwrap();
        click(&mut source, at);
        assert_eq!(source.selected_text().as_deref(), Some("two"));
        let menu_trigger = |phase| {
            UiEvent::Pointer(PointerEvent {
                phase,
                position: at,
                button: Some(PointerButton::Secondary),
                buttons: 2,
                modifiers: Modifiers::empty(),
                properties: PointerProperties::default(),
            })
        };
        source.handle_event(menu_trigger(PointerPhase::Down));
        if cfg!(target_os = "windows") {
            source.handle_event(menu_trigger(PointerPhase::Up));
        }
        let menu = source.take_effect().unwrap();
        assert!(
            matches!(&menu.payload, EffectPayload::ContextMenuShow(menu) if menu.items.len() == 3)
        );
        source.complete_effect(EffectCompletion {
            id: menu.id,
            op: menu.payload.op(),
            result: EffectResult::ContextMenuSelection(Some("copy".into())),
        });
        let write = source.take_effect().unwrap();
        assert!(matches!(write.payload, EffectPayload::ClipboardWrite { text } if text == "two"));
    }

    #[test]
    fn unicode_units_do_not_split_combining_sequences_emoji_or_crlf() {
        let text = "e\u{301} 👩‍👩‍👧‍👧 next";
        assert_eq!(&text[unit_range(text, 1, 2)], "e\u{301}");
        let emoji = text.find('👩').unwrap();
        let range = unit_range(text, emoji + 4, 2);
        assert_eq!(&text[range], "👩‍👩‍👧‍👧");
        assert_eq!(grapheme_floor(text, emoji + 4), emoji);
        assert_eq!(
            &"first\r\nsecond"[unit_range("first\r\nsecond", 8, 3)],
            "second"
        );
        assert_eq!(
            &"first\r\nsecond"[unit_range("first\r\nsecond", 6, 3)],
            "first"
        );
    }
}
