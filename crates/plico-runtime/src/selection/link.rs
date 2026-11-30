// Link regions use the paragraph's genuine line fragments, including wrap and BiDi.
use super::*;
use plico::InlineLink;
use plico_renderer::{SemanticAction, SemanticNode, SemanticRelations, SemanticRole};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct LinkTarget {
    pub(crate) owner: Entity,
    index: usize,
    pub(crate) id: u64,
}

impl LinkTarget {
    pub(super) fn new(engine: &Engine, owner: Entity, index: usize) -> Option<Self> {
        Some(Self {
            owner,
            index,
            id: engine.inline_link_id(owner, index)?,
        })
    }

    pub(crate) fn link(self, engine: &Engine) -> Option<&InlineLink> {
        (engine.inline_link_id(self.owner, self.index) == Some(self.id))
            .then(|| &engine.inline_links(self.owner)[self.index])
    }
}

#[derive(Default)]
pub(super) struct Links {
    pub(super) hovered: Option<LinkTarget>,
    pub(super) press: Option<(LinkTarget, Point, PointerId)>,
    focused: Option<LinkTarget>,
}

impl Adapter {
    pub(crate) fn link_at(&self, engine: &Engine, entity: Entity, at: Point) -> Option<LinkTarget> {
        let links = engine.inline_links(entity);
        if links.is_empty() {
            return None;
        }
        let paragraph = self
            .selection
            .paragraphs
            .iter()
            .find(|p| p.entity == entity)?;
        let id = self.backend_id(entity)?;
        if !self.visual_contains(id, at.x, at.y) {
            return None;
        }
        let node = self.placed.get(*self.placed_indices.get(&id)?)?;
        let p = self.layout_point(id, at.x, at.y)?;
        let [x, y] = [
            p.x as f32 - node.content_origin[0],
            p.y as f32 - node.content_origin[1],
        ];
        let index = links.iter().position(|link| {
            paragraph.layout.selection_rects(link.range()).iter().any(
                |&[left, top, right, bottom]| {
                    (left..right).contains(&x) && (top..bottom).contains(&y)
                },
            )
        })?;
        LinkTarget::new(engine, entity, index)
    }

    pub(super) fn activate_inline_link(&mut self, engine: &mut Engine, target: LinkTarget) -> bool {
        if !self.modal_allows(engine, target.owner)
            || !engine
                .node(target.owner)
                .is_some_and(|node| !node.style.disabled)
        {
            return false;
        }
        let Some(link) = target.link(engine).filter(|link| link.can_activate()) else {
            return false;
        };
        if link.is_scoped() {
            let Some(document) = self.inline_link_scope(target) else {
                return false;
            };
            engine.queue_inline_link_activation(document, link.activation());
        } else {
            engine.request_open_url(link.url().to_owned());
        }
        true
    }

    pub(crate) fn inline_link_scope(&self, link: LinkTarget) -> Option<Entity> {
        self.selection
            .paragraphs
            .iter()
            .find(|paragraph| paragraph.entity == link.owner)
            .map(|paragraph| paragraph.group)
    }

    pub(crate) fn enter_inline_links(&mut self, engine: &Engine, backwards: bool) {
        self.selection.links.focused = self.focused.and_then(|owner| {
            let links = engine.inline_links(owner);
            let index = if backwards {
                links.iter().rposition(InlineLink::can_activate)?
            } else {
                links.iter().position(InlineLink::can_activate)?
            };
            LinkTarget::new(engine, owner, index)
        });
        self.selection_dirty |= self.selection.links.focused.is_some();
    }

    pub(crate) fn step_inline_link(&mut self, engine: &Engine, backwards: bool) -> bool {
        let Some(current) = self.focused_inline_link(engine) else {
            return false;
        };
        let links = engine.inline_links(current.owner);
        let index = if backwards {
            links[..current.index]
                .iter()
                .rposition(InlineLink::can_activate)
        } else {
            let start = current.index + 1;
            links[start..]
                .iter()
                .position(InlineLink::can_activate)
                .map(|i| start + i)
        };
        let Some(next) = index.and_then(|index| LinkTarget::new(engine, current.owner, index))
        else {
            self.selection.links.focused = None;
            self.selection_dirty = true;
            return false;
        };
        self.selection.links.focused = Some(next);
        self.selection_dirty = true;
        true
    }

    pub(crate) fn reconcile_inline_focus(&mut self, engine: &Engine) {
        if let Some(target) = self.selection.links.focused
            && self.focused_inline_link(engine).is_none()
        {
            self.selection.links.focused = None;
            if self.focused == Some(target.owner) {
                self.focused = None;
            }
            self.selection_dirty = true;
        }
    }

    pub(crate) fn focused_inline_link(&self, engine: &Engine) -> Option<LinkTarget> {
        self.selection
            .links
            .focused
            .filter(|target| self.focused == Some(target.owner) && target.link(engine).is_some())
    }

    pub(super) fn activate_focused_inline_link(&mut self, engine: &mut Engine) -> bool {
        self.focused_inline_link(engine)
            .is_some_and(|link| self.activate_inline_link(engine, link))
    }

    pub(crate) fn inline_link_focus_id(&self, engine: &Engine) -> Option<u64> {
        self.focused_inline_link(engine).map(|link| link.id)
    }

    pub(super) fn inline_link_focus_range(
        &self,
        engine: &Engine,
    ) -> Option<(Entity, usize, usize)> {
        let focused = self
            .focused_inline_link(engine)
            .filter(|_| self.focus_visible)?;
        let range = focused.link(engine)?.range();
        Some((focused.owner, range.start, range.end))
    }

    pub(crate) fn inline_link_cursor(&self, engine: &Engine) -> bool {
        !self.selection.dragging
            && self.selection.links.hovered.is_some_and(|target| {
                target.link(engine).is_some_and(InlineLink::can_activate)
                    && self.modal_allows(engine, target.owner)
                    && engine
                        .node(target.owner)
                        .is_some_and(|node| !node.style.disabled)
            })
    }

    pub(crate) fn inline_tooltip_bounds(
        &self,
        engine: &Engine,
        link: LinkTarget,
        at: Option<Point>,
    ) -> Option<[f32; 4]> {
        let range = link.link(engine)?.range();
        let id = self.backend_id(link.owner)?;
        let Some(at) = at else {
            let bounds = self.inline_text_bounds(link.owner, range)?;
            return self
                .visual_rect(id, bounds.map(f64::from))
                .map(|r| r.map(|x| x as f32));
        };
        let local = self.layout_point(id, at.x, at.y)?;
        let (origin, fragments) = self.inline_text_geometry(link.owner, range)?;
        let x = local.x as f32 - origin[0];
        let y = local.y as f32 - origin[1];
        let [l, t, r, b] = fragments
            .into_iter()
            .find(|&[l, t, r, b]| (l..r).contains(&x) && (t..b).contains(&y))?;
        self.visual_rect(
            id,
            [l + origin[0], t + origin[1], r + origin[0], b + origin[1]].map(f64::from),
        )
        .map(|r| r.map(|x| x as f32))
    }

    fn inline_text_geometry(
        &self,
        owner: Entity,
        range: Range<usize>,
    ) -> Option<([f32; 2], Vec<[f32; 4]>)> {
        let paragraph = self
            .selection
            .paragraphs
            .iter()
            .find(|p| p.entity == owner)?;
        let id = self.backend_id(owner)?;
        let origin = self.placed[*self.placed_indices.get(&id)?].content_origin;
        Some((origin, paragraph.layout.selection_rects(range)))
    }

    fn inline_text_bounds(&self, owner: Entity, range: Range<usize>) -> Option<[f32; 4]> {
        let (origin, fragments) = self.inline_text_geometry(owner, range)?;
        fragments
            .into_iter()
            .map(|r| {
                [
                    r[0] + origin[0],
                    r[1] + origin[1],
                    r[2] + origin[0],
                    r[3] + origin[1],
                ]
            })
            .reduce(|a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            })
    }

    pub(crate) fn inline_focus_bounds(&self, engine: &Engine, owner: Entity) -> Option<[f32; 4]> {
        let target = self
            .focused_inline_link(engine)
            .filter(|link| link.owner == owner)?;
        self.inline_text_bounds(owner, target.link(engine)?.range())
    }

    pub(crate) fn append_inline_link_semantics(
        &self,
        engine: &Engine,
        nodes: &mut Vec<SemanticNode>,
    ) {
        let mut added = Vec::new();
        for paragraph in &self.selection.paragraphs {
            let links = engine.inline_links(paragraph.entity);
            if links.is_empty() {
                continue;
            }
            let Some(id) = self.backend_id(paragraph.entity) else {
                continue;
            };
            let Some(parent) = nodes.iter_mut().find(|n| n.id == paragraph.entity.raw()) else {
                continue;
            };
            for (index, link) in links.iter().enumerate() {
                if !link.can_activate() {
                    continue;
                }
                let Some(target) = LinkTarget::new(engine, paragraph.entity, index) else {
                    continue;
                };
                let range = link.range();
                let Some(label) = paragraph.text.get(range.clone()) else {
                    continue;
                };
                let Some(bounds) = self
                    .inline_text_bounds(paragraph.entity, range)
                    .and_then(|r| self.visual_rect(id, r.map(f64::from)))
                else {
                    continue;
                };
                parent.children.push(target.id);
                added.push(SemanticNode {
                    id: target.id,
                    role: SemanticRole::Link,
                    label: Some(label.to_owned()),
                    bounds: bounds.map(|v| v as f32),
                    relations: Some(Box::new(SemanticRelations {
                        description: link.description().map(str::to_owned),
                        ..Default::default()
                    })),
                    value: None,
                    numeric_value: None,
                    min_numeric_value: None,
                    max_numeric_value: None,
                    numeric_value_step: None,
                    children: Vec::new(),
                    controls: Vec::new(),
                    described_by: Vec::new(),
                    active_descendant: None,
                    disabled: false,
                    states: Default::default(),
                });
            }
        }
        nodes.extend(added);
    }

    pub(crate) fn inline_link_semantic_action(
        &mut self,
        engine: &mut Engine,
        id: u64,
        action: SemanticAction,
    ) -> bool {
        let Some(target) = self.selection.paragraphs.iter().find_map(|p| {
            (0..engine.inline_links(p.entity).len())
                .filter(|&i| engine.inline_links(p.entity)[i].can_activate())
                .find_map(|i| LinkTarget::new(engine, p.entity, i).filter(|target| target.id == id))
        }) else {
            return false;
        };
        if !self.modal_allows(engine, target.owner)
            || !engine
                .node(target.owner)
                .is_some_and(|node| !node.style.disabled)
        {
            return false;
        }
        match action {
            SemanticAction::Click { .. } => self.activate_inline_link(engine, target),
            SemanticAction::Focus { .. } => {
                if let Some((buffer, _)) = self.focused.and_then(|e| engine.input(e)) {
                    buffer.edit(plico::InputEdit::ClearPreedit);
                }
                self.focused = Some(target.owner);
                self.focus_visible = true;
                self.reveal_focus = true;
                self.selection.links.focused = Some(target);
                self.selection_dirty = true;
                true
            }
            SemanticAction::Blur { .. } if self.focused_inline_link(engine) == Some(target) => {
                self.focused = None;
                self.selection.links.focused = None;
                self.selection_dirty = true;
                true
            }
            SemanticAction::ScrollIntoView { .. } => {
                self.reveal_target = Some(target.owner);
                true
            }
            _ => false,
        }
    }
}
