//! Read-only text selection over retained paragraphs. Unit-based drag follows
//! MyGO ui/textselection.go (MIT, e577a4d7; see licenses/MyGo-MIT.txt).

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use kurbo::{Point, Rect};
use plico::{
    ClipboardContent, SelectedText, SelectionCopyMode, StandardShortcut, grapheme_floor, unit_range,
};
use plico_renderer::{
    ClipboardRequest, KeyEvent, KeyPhase, PointerButton, PointerEvent, PointerId, PointerPhase,
};

use crate::{
    DirtyFlags, EventResult, NodeId, Widget,
    tree::TreeInner,
    widgets::{ScrollWidget, TextWidget, click_sequence::ClickSequence},
};

mod edge_scroll;
mod inline_menu;
mod menu;
pub(crate) use menu::SelectionMenu;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Endpoint {
    node: NodeId,
    byte: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Span {
    scope: NodeId,
    anchor: Endpoint,
    head: Endpoint,
}

struct Drag {
    pointer: PointerId,
    origin: Point,
    edge: Option<edge_scroll::DragPoint>,
    initial: Span,
    unit: u8,
    link: Option<crate::Key>,
    moved: bool,
}

type FormatCopy = Box<dyn Fn(&[SelectedText<'_>], SelectionCopyMode) -> Option<ClipboardContent>>;

pub(crate) struct CopyProvider {
    pub(crate) format: FormatCopy,
    pub(crate) source_label: String,
}

#[derive(Default)]
pub(crate) struct Selection {
    scopes: HashSet<NodeId>,
    pub(crate) copy_providers: HashMap<NodeId, CopyProvider>,
    inline_menus: inline_menu::InlineMenus,
    span: Option<Span>,
    ranges: HashMap<NodeId, Range<usize>>,
    drag: Option<Drag>,
    clicks: ClickSequence,
    last_paragraph: Option<NodeId>,
}

impl Selection {
    pub(crate) fn set_scope(&mut self, scope: NodeId, enabled: bool) {
        if enabled {
            self.scopes.insert(scope);
        } else if !self.scopes.is_empty() {
            self.scopes.remove(&scope);
            self.copy_providers.remove(&scope);
            self.inline_menus.remove(scope);
        }
    }

    pub(crate) fn range(&self, id: NodeId) -> Option<Range<usize>> {
        self.ranges.get(&id).cloned()
    }

    /// A replaced paragraph cannot keep byte offsets from its old text.
    pub(crate) fn paragraph_replaced(&mut self, id: NodeId) {
        if self
            .span
            .is_some_and(|span| span.anchor.node == id || span.head.node == id)
            || self.ranges.contains_key(&id)
        {
            self.span = None;
            self.cancel_drag();
        }
    }

    pub(crate) fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub(crate) fn cancel_drag(&mut self) {
        self.drag = None;
        self.clicks.clear();
        self.last_paragraph = None;
    }

    fn scope_of(&self, tree: &TreeInner, id: NodeId) -> Option<NodeId> {
        let mut current = Some(id);
        while let Some(node) = current {
            let pod = tree.get_pod(node)?;
            let widget = pod.widget.as_deref()?;
            if blocks_selection(widget) {
                return None;
            }
            if self.scopes.contains(&node) {
                return Some(node);
            }
            current = (!widget.is_overlay()).then_some(pod.parent).flatten();
        }
        None
    }

    fn hit(&self, tree: &TreeInner, point: Point) -> Option<(NodeId, NodeId)> {
        if self.scopes.is_empty() {
            return None;
        }
        tree.hit_at(point, |id, widget, overlay| {
            if let Some(text) = widget.as_any().downcast_ref::<TextWidget>() {
                if text.selectable && !text.content.is_empty() {
                    self.scope_of(tree, id).map(|scope| Some((scope, id)))
                } else {
                    None
                }
            } else if overlay.is_some() || blocks_selection(widget) {
                Some(None)
            } else {
                None
            }
        })
        .flatten()
    }

    fn paragraphs(&self, tree: &TreeInner, scope: NodeId) -> Vec<NodeId> {
        let mut paragraphs = Vec::new();
        let mut nodes = vec![scope];
        while let Some(id) = nodes.pop() {
            let Some(pod) = tree.get_pod(id) else {
                continue;
            };
            let Some(widget) = pod.widget.as_deref() else {
                continue;
            };
            if id != scope
                && (self.scopes.contains(&id) || widget.is_overlay() || blocks_selection(widget))
            {
                continue;
            }
            if let Some(text) = widget.as_any().downcast_ref::<TextWidget>() {
                if text.selectable && !text.content.is_empty() {
                    paragraphs.push(id);
                }
            } else {
                nodes.extend(pod.children.iter().rev().map(|&(_, id)| id));
            }
        }
        paragraphs
    }

    fn update_ranges(&mut self, tree: &mut TreeInner) {
        if self.span.is_none() && self.ranges.is_empty() {
            return;
        }
        let mut next = HashMap::new();
        if let Some(span) = self.span {
            let allowed = self.scopes.contains(&span.scope)
                && self.scope_of(tree, span.anchor.node) == Some(span.scope)
                && self.scope_of(tree, span.head.node) == Some(span.scope)
                && tree.in_active_modal(span.scope);
            if allowed {
                let paragraphs = self.paragraphs(tree, span.scope);
                if let Some((start, end)) = indexed_span(&paragraphs, span) {
                    for (index, &id) in paragraphs.iter().enumerate().take(end.0 + 1).skip(start.0)
                    {
                        let Some(text) = text_widget(tree, id) else {
                            continue;
                        };
                        let from = if index == start.0 {
                            grapheme_floor(&text.content, start.1)
                        } else {
                            0
                        };
                        let to = if index == end.0 {
                            grapheme_floor(&text.content, end.1)
                        } else {
                            text.content.len()
                        };
                        if from < to {
                            next.insert(id, from..to);
                        }
                    }
                }
            } else {
                self.span = None;
                self.cancel_drag();
            }
        }
        for (id, range) in &self.ranges {
            if next.get(id) != Some(range) && tree.get_pod(*id).is_some() {
                tree.mark_dirty(*id, DirtyFlags::PAINT);
            }
        }
        for (id, range) in &next {
            if self.ranges.get(id) != Some(range) {
                tree.mark_dirty(*id, DirtyFlags::PAINT);
            }
        }
        self.ranges = next;
    }

    fn pointer(
        &mut self,
        tree: &mut TreeInner,
        event: &PointerEvent,
        point: Point,
    ) -> Option<EventResult> {
        let mut activated = false;
        match event.phase {
            PointerPhase::Down if event.button == Some(PointerButton::Primary) => {
                let Some((scope, node)) = self.hit(tree, point) else {
                    self.span = None;
                    self.cancel_drag();
                    let needs_paint = !self.ranges.is_empty();
                    self.update_ranges(tree);
                    return needs_paint.then_some(EventResult {
                        request_paint: true,
                        ..EventResult::IGNORED
                    });
                };
                let at = hit_endpoint(tree, node, point)?;
                if self.last_paragraph != Some(node) {
                    self.clicks.clear();
                }
                let unit = self
                    .clicks
                    .press(event, tree.event_time, tree.multi_click_settings);
                self.last_paragraph = Some(node);
                let (anchor, head) = if unit > 1 {
                    selected_unit(tree, at, unit)?
                } else {
                    let anchor = self
                        .span
                        .filter(|span| span.scope == scope && event.modifiers.shift())
                        .map_or(at, |span| span.anchor);
                    (anchor, at)
                };
                let span = Span {
                    scope,
                    anchor,
                    head,
                };
                self.span = Some(span);
                self.drag = Some(Drag {
                    pointer: event.properties.id,
                    origin: point,
                    edge: None,
                    initial: span,
                    unit,
                    link: inline_link_at(tree, node, point).map(|(_, key)| key),
                    moved: false,
                });
                tree.set_focus_visible(false);
                tree.set_focus(Some(node));
                tree.pressed = None;
            }
            PointerPhase::Move => {
                let drag = self
                    .drag
                    .as_mut()
                    .filter(|drag| drag.pointer == event.properties.id)?;
                drag.moved |= drag.origin.distance(point) > tree.multi_click_settings.distance;
                drag.edge = Some(edge_scroll::DragPoint {
                    position: point,
                    last_tick: tree.event_time,
                });
                self.extend_drag(tree, point)?;
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                let drag = self
                    .drag
                    .as_ref()
                    .filter(|drag| drag.pointer == event.properties.id)?;
                let moved =
                    drag.moved || drag.origin.distance(point) > tree.multi_click_settings.distance;
                if event.phase == PointerPhase::Up
                    && drag.unit == 1
                    && !moved
                    && self.span.is_some_and(|span| span.anchor == span.head)
                    && let Some(link) = drag.link
                    && let Some((_, node)) = self.hit(tree, point)
                    && drag.initial.head.node == node
                    && let Some((index, key)) = inline_link_at(tree, node, point)
                    && key == link
                    && let Some(text) = tree
                        .pod_mut(node)
                        .widget
                        .as_deref_mut()
                        .and_then(|widget| widget.as_any_mut().downcast_mut::<TextWidget>())
                {
                    activated = text.activate_inline(index);
                    if activated {
                        tree.pending_inline_event = Some(node);
                    }
                }
                if event.phase == PointerPhase::Cancel || moved {
                    self.cancel_drag();
                } else {
                    self.drag = None;
                }
            }
            PointerPhase::Leave => {
                self.clicks.clear();
                return None;
            }
            _ => return None,
        }
        self.update_ranges(tree);
        Some(EventResult {
            request_rebuild: activated,
            ..redraw()
        })
    }

    fn extend_drag(&mut self, tree: &TreeInner, point: Point) -> Option<()> {
        let drag = self.drag.as_ref()?;
        let paragraphs = self.paragraphs(tree, drag.initial.scope);
        let node = nearest_paragraph(tree, &paragraphs, point)?;
        let at = hit_endpoint(tree, node, point)?;
        let mut span = drag.initial;
        if drag.unit == 1 {
            span.head = at;
        } else {
            let (start, end) = selected_unit(tree, at, drag.unit)?;
            let initial = index_of(&paragraphs, span.anchor)?;
            if index_of(&paragraphs, at)? < initial {
                span.anchor = span.head;
                span.head = start;
            } else if index_of(&paragraphs, end)? >= index_of(&paragraphs, span.head)? {
                span.head = end;
            }
        }
        self.span = Some(span);
        Some(())
    }

    fn focused_span(&self, tree: &TreeInner) -> Option<Span> {
        let span = self.span?;
        (tree.window_focused
            && self.scope_of(tree, tree.focused?) == Some(span.scope)
            && tree.in_active_modal(span.scope))
        .then_some(span)
    }

    fn selected_text(&self, tree: &TreeInner, scope: NodeId) -> Option<String> {
        let parts: Vec<_> = self
            .paragraphs(tree, scope)
            .into_iter()
            .filter_map(|id| text_widget(tree, id)?.content.get(self.range(id)?))
            .collect();
        (!parts.is_empty()).then(|| parts.join("\n"))
    }

    fn copy(
        &self,
        tree: &TreeInner,
        scope: NodeId,
        mode: SelectionCopyMode,
    ) -> Option<ClipboardRequest> {
        if let Some(provider) = self.copy_providers.get(&scope) {
            let parts = self
                .paragraphs(tree, scope)
                .into_iter()
                .enumerate()
                .filter_map(|(index, id)| {
                    Some(SelectedText {
                        index,
                        text: &text_widget(tree, id)?.content,
                        range: self.range(id)?,
                    })
                })
                .collect::<Vec<_>>();
            if let Some(content) = (provider.format)(&parts, mode) {
                return Some(ClipboardRequest::WriteContent(Box::new(content)));
            }
        }
        if mode == SelectionCopyMode::Display {
            self.selected_text(tree, scope).map(ClipboardRequest::Write)
        } else {
            None
        }
    }

    fn select_all(&mut self, tree: &TreeInner, scope: NodeId) -> Option<()> {
        let paragraphs = self.paragraphs(tree, scope);
        let first = *paragraphs.first()?;
        let last = *paragraphs.last()?;
        self.span = Some(Span {
            scope,
            anchor: Endpoint {
                node: first,
                byte: 0,
            },
            head: Endpoint {
                node: last,
                byte: text_widget(tree, last)?.content.len(),
            },
        });
        Some(())
    }

    fn key(&mut self, tree: &mut TreeInner, event: &KeyEvent) -> Option<EventResult> {
        if event.phase != KeyPhase::Down {
            return None;
        }
        let span = self.focused_span(tree)?;
        let copy_source = self.copy_providers.contains_key(&span.scope)
            && event.modifiers.primary_shortcut()
            && event.modifiers.shift()
            && event.key_without_modifiers.eq_ignore_ascii_case("c");
        if copy_source || event.matches_standard_shortcut(StandardShortcut::Copy) {
            let mode = if copy_source {
                SelectionCopyMode::Source
            } else {
                SelectionCopyMode::Display
            };
            return Some(EventResult {
                consume_key_text: true,
                clipboard: self.copy(tree, span.scope, mode),
                ..EventResult::HANDLED
            });
        }
        if event.matches_standard_shortcut(StandardShortcut::SelectAll) {
            self.select_all(tree, span.scope)?;
        } else if event.key == "Escape" && !self.ranges.is_empty() {
            self.span = Some(Span {
                anchor: span.head,
                ..span
            });
            self.cancel_drag();
        } else {
            return None;
        }
        self.update_ranges(tree);
        Some(EventResult {
            consume_key_text: true,
            ..redraw()
        })
    }
}

impl TreeInner {
    pub(crate) fn selected_static_text(&self) -> Option<String> {
        let scope = self.text_selection.focused_span(self)?.scope;
        match self
            .text_selection
            .copy(self, scope, SelectionCopyMode::Display)?
        {
            ClipboardRequest::Write(text) => Some(text),
            ClipboardRequest::WriteContent(content) => content.text,
            _ => None,
        }
    }

    pub(crate) fn selection_scope(&self, node: NodeId) -> Option<NodeId> {
        self.text_selection.scope_of(self, node)
    }

    pub(crate) fn selection_hit(&self, point: Point) -> Option<NodeId> {
        self.text_selection.hit(self, point).map(|(_, node)| node)
    }

    pub(crate) fn select_with_pointer(
        &mut self,
        event: &PointerEvent,
        point: Point,
    ) -> Option<EventResult> {
        if self.text_selection.scopes.is_empty()
            || (event.phase == PointerPhase::Move && !self.text_selection.dragging())
        {
            return None;
        }
        let mut selection = std::mem::take(&mut self.text_selection);
        let result = selection.pointer(self, event, point);
        self.text_selection = selection;
        result
    }

    pub(crate) fn select_with_key(&mut self, event: &KeyEvent) -> Option<EventResult> {
        self.text_selection.span?;
        let mut selection = std::mem::take(&mut self.text_selection);
        let result = selection.key(self, event);
        self.text_selection = selection;
        result
    }

    pub(crate) fn refresh_text_selection(&mut self) {
        if self.text_selection.span.is_some() || !self.text_selection.ranges.is_empty() {
            let mut selection = std::mem::take(&mut self.text_selection);
            selection.update_ranges(self);
            self.text_selection = selection;
        }
    }

    pub(crate) fn validate_modal_text_selection(&mut self) {
        if self
            .text_selection
            .span
            .is_some_and(|span| !self.in_active_modal(span.scope))
        {
            self.refresh_text_selection();
        }
    }
}

fn redraw() -> EventResult {
    EventResult {
        request_paint: true,
        ..EventResult::HANDLED
    }
}

fn blocks_selection(widget: &dyn Widget) -> bool {
    widget.interactive() && !widget.as_any().is::<ScrollWidget>()
}

fn text_widget(tree: &TreeInner, id: NodeId) -> Option<&TextWidget> {
    tree.get_pod(id)?.widget.as_deref()?.as_any().downcast_ref()
}

fn inline_link_at(tree: &TreeInner, node: NodeId, point: Point) -> Option<(usize, crate::Key)> {
    let point = tree.get_pod(node)?.world_to_local(point);
    text_widget(tree, node)?.inline_link_at(Point::ORIGIN + point)
}

fn hit_endpoint(tree: &TreeInner, id: NodeId, point: Point) -> Option<Endpoint> {
    let text = text_widget(tree, id)?;
    let point = tree.get_pod(id)?.world_to_local(point);
    let byte = text
        .selection_layout()?
        .hit_test(point.x as f32, point.y as f32);
    Some(Endpoint {
        node: id,
        byte: grapheme_floor(&text.content, byte),
    })
}

fn selected_unit(tree: &TreeInner, at: Endpoint, unit: u8) -> Option<(Endpoint, Endpoint)> {
    let range = unit_range(&text_widget(tree, at.node)?.content, at.byte, unit);
    Some((
        Endpoint {
            byte: range.start,
            ..at
        },
        Endpoint {
            byte: range.end,
            ..at
        },
    ))
}

fn index_of(paragraphs: &[NodeId], endpoint: Endpoint) -> Option<(usize, usize)> {
    let index = paragraphs.iter().position(|&id| id == endpoint.node)?;
    Some((index, endpoint.byte))
}

fn indexed_span(paragraphs: &[NodeId], span: Span) -> Option<((usize, usize), (usize, usize))> {
    let anchor = index_of(paragraphs, span.anchor)?;
    let head = index_of(paragraphs, span.head)?;
    Some((anchor.min(head), anchor.max(head)))
}

fn nearest_paragraph(tree: &TreeInner, paragraphs: &[NodeId], point: Point) -> Option<NodeId> {
    paragraphs
        .iter()
        .filter_map(|&id| {
            let bounds = visible_bounds(tree, id)?;
            let dx = (bounds.x0 - point.x).max(point.x - bounds.x1).max(0.);
            let dy = (bounds.y0 - point.y).max(point.y - bounds.y1).max(0.);
            Some((id, dx.hypot(dy)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

fn visible_bounds(tree: &TreeInner, id: NodeId) -> Option<Rect> {
    let mut rect = tree.rect_of(id)?.intersect(Rect::new(
        0.,
        0.,
        tree.viewport.width.into(),
        tree.viewport.height.into(),
    ));
    let mut current = tree.get_pod(id)?.parent;
    while let Some(ancestor) = current {
        let pod = tree.get_pod(ancestor)?;
        let widget = pod.widget.as_deref()?;
        if widget.clips_children() {
            rect = rect.intersect(pod.world_rect);
        }
        if widget.is_overlay() {
            break;
        }
        current = pod.parent;
    }
    (!rect.is_zero_area()).then_some(rect)
}
