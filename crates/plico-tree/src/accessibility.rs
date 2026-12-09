use rustc_hash::FxHashMap;
use std::collections::HashMap;

use kurbo::Point;
use plico_renderer::{PointerButton, PointerEvent, PointerId, PointerPhase, SemanticNode};

use crate::{EventResult, NodeId, Tree, Ui, tree::TreeInner};

/// A mounted node or text supplied only to assistive technology.
#[derive(Clone, PartialEq, Eq)]
pub enum AccessibleReference {
    Node(NodeId),
    Text(String),
}

impl From<NodeId> for AccessibleReference {
    fn from(node: NodeId) -> Self {
        Self::Node(node)
    }
}

impl From<&str> for AccessibleReference {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

#[derive(Default)]
struct Relations {
    label: Option<NodeId>,
    hints: Vec<AccessibleReference>,
    errors: Vec<AccessibleReference>,
    invalid: Option<bool>,
}

#[derive(Default)]
pub(crate) struct Accessibility {
    // The declaring scope owns the links. A memo hit retains its entire scope.
    declarations: FxHashMap<NodeId, FxHashMap<NodeId, Relations>>,
    control_by_caption: HashMap<NodeId, NodeId>,
    pressed: Option<(PointerId, NodeId, NodeId)>,
}

impl Accessibility {
    pub(crate) fn remove(&mut self, scope: NodeId) {
        self.declarations.remove(&scope);
    }

    fn relations(&mut self, scope: NodeId, control: NodeId) -> &mut Relations {
        self.declarations
            .entry(scope)
            .or_default()
            .entry(control)
            .or_default()
    }
}

impl Ui<'_> {
    /// Name the control using a visible caption and forward caption clicks to it.
    pub fn labelled_by(&mut self, control: NodeId, caption: NodeId) {
        if control != caption {
            self.tree
                .accessibility
                .relations(self.parent, control)
                .label = Some(caption);
        }
    }

    /// Append help text in announcement order, deduplicating identical sources.
    pub fn described_by(&mut self, control: NodeId, reference: impl Into<AccessibleReference>) {
        Self::add_accessible_reference(
            control,
            &mut self
                .tree
                .accessibility
                .relations(self.parent, control)
                .hints,
            reference.into(),
        );
    }

    /// Append an error to announce before help text while the control is invalid.
    pub fn error_message(&mut self, control: NodeId, reference: impl Into<AccessibleReference>) {
        Self::add_accessible_reference(
            control,
            &mut self
                .tree
                .accessibility
                .relations(self.parent, control)
                .errors,
            reference.into(),
        );
    }

    /// Report the control as invalid and expose its declared error messages.
    pub fn set_invalid(&mut self, control: NodeId, invalid: bool) {
        self.tree
            .accessibility
            .relations(self.parent, control)
            .invalid = Some(invalid);
    }

    fn add_accessible_reference(
        control: NodeId,
        references: &mut Vec<AccessibleReference>,
        reference: AccessibleReference,
    ) {
        if reference != AccessibleReference::Node(control) && !references.contains(&reference) {
            references.push(reference);
        }
    }
}

impl TreeInner {
    pub(super) fn resolve_captions(&mut self) {
        self.accessibility.control_by_caption.clear();
        let mut labels = HashMap::new();
        for (&owner, controls) in &self.accessibility.declarations {
            for (&control, link) in controls {
                if let Some(label) = link.label {
                    let entry = labels.entry(control).or_insert((owner, label));
                    if owner.raw() > entry.0.raw() {
                        *entry = (owner, label);
                    }
                }
            }
        }
        for (control, (_, caption)) in labels {
            if self.get_pod(control).is_some() && self.get_pod(caption).is_some() {
                let target = self
                    .accessibility
                    .control_by_caption
                    .entry(caption)
                    .or_insert(control);
                if control.raw() > target.raw() {
                    *target = control;
                }
            }
        }
    }

    pub(super) fn caption_control(&self, caption: NodeId) -> Option<NodeId> {
        let control = *self.accessibility.control_by_caption.get(&caption)?;
        let target = self.get_pod(control)?.widget.as_deref()?;
        (target.focusable() && !self.is_inert(control)).then_some(control)
    }

    fn caption_at(&self, point: Point) -> Option<(NodeId, NodeId)> {
        self.hit_at(point, |id, widget, overlay| {
            if let Some(control) = self.caption_control(id) {
                return Some(Some((id, control)));
            }
            (widget.interactive() || overlay.is_some()).then_some(None)
        })
        .flatten()
    }

    pub(super) fn project_accessible_relations(&self, nodes: &mut [SemanticNode]) {
        if self.accessibility.declarations.is_empty() {
            return;
        }
        let index: HashMap<_, _> = nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id, i))
            .collect();
        let mut declared: Vec<_> = self.accessibility.declarations.iter().collect();
        declared.sort_unstable_by_key(|(scope, _)| scope.raw());
        let mut combined = HashMap::<NodeId, Relations>::new();
        for (_, controls) in declared {
            for (&control, relations) in controls {
                let state = combined.entry(control).or_default();
                state.label = relations.label.or(state.label);
                state.invalid = relations.invalid.or(state.invalid);
                for (sources, target) in [
                    (&relations.hints, &mut state.hints),
                    (&relations.errors, &mut state.errors),
                ] {
                    for source in sources {
                        if !target.contains(source) {
                            target.push(source.clone());
                        }
                    }
                }
            }
        }
        let mut projects = Vec::new();
        for (control, state) in combined {
            let Some(&at) = index.get(&control.raw()) else {
                continue;
            };
            let label = state.label.and_then(|label| {
                let &from = index.get(&label.raw())?;
                Some((label.raw(), reference_text(nodes, &index, from)?))
            });
            let invalid = state.invalid.unwrap_or(nodes[at].states.invalid);
            let mut description = Vec::new();
            let mut errors = Vec::new();
            let mut hints = Vec::new();
            for (sources, targets) in [
                (if invalid { &state.errors[..] } else { &[] }, &mut errors),
                (&state.hints[..], &mut hints),
            ] {
                for source in sources {
                    match source {
                        AccessibleReference::Text(text) => description.push(text.clone()),
                        AccessibleReference::Node(node) => {
                            if let Some(&from) = index.get(&node.raw()) {
                                targets.push(node.raw());
                                if let Some(text) = reference_text(nodes, &index, from) {
                                    description.push(text);
                                }
                            }
                        }
                    }
                }
            }
            projects.push((at, label, invalid, description, errors, hints));
        }
        for (at, label, invalid, mut description, errors, hints) in projects {
            let node = &mut nodes[at];
            node.states.invalid = invalid;
            let relations = node.relations.get_or_insert_with(Default::default);
            if let Some((id, text)) = label {
                relations.labelled_by = Some(id);
                node.label = Some(text);
            }
            if let Some(existing) = relations.description.take() {
                description.push(existing);
            }
            relations.description = (!description.is_empty()).then(|| description.join("\n"));
            for source in &errors {
                if !node.described_by.contains(source) {
                    node.described_by.push(*source);
                }
            }
            relations.error_messages.extend(errors);
            for source in hints {
                if !node.described_by.contains(&source) {
                    node.described_by.push(source);
                }
            }
        }
    }
}

fn reference_text(
    nodes: &[SemanticNode],
    index: &HashMap<u64, usize>,
    at: usize,
) -> Option<String> {
    let node = &nodes[at];
    if let Some(label) = &node.label
        && !label.is_empty()
    {
        return Some(label.clone());
    }
    let contents: Vec<_> = node
        .children
        .iter()
        .filter_map(|child| reference_text(nodes, index, *index.get(child)?))
        .collect();
    (!contents.is_empty()).then(|| contents.join(" "))
}

impl Tree {
    pub(super) fn cancel_caption_press(&mut self) {
        self.inner.accessibility.pressed = None;
    }

    pub(super) fn caption_pointer(
        &mut self,
        event: &PointerEvent,
        point: Point,
    ) -> Option<EventResult> {
        if self.inner.accessibility.control_by_caption.is_empty()
            && self.inner.accessibility.pressed.is_none()
        {
            return None;
        }
        match event.phase {
            PointerPhase::Down
                if event.properties.primary && event.button == Some(PointerButton::Primary) =>
            {
                self.cancel_caption_press();
                let (caption, control) = self.inner.caption_at(point)?;
                self.inner.accessibility.pressed = Some((event.properties.id, caption, control));
                Some(EventResult::HANDLED)
            }
            PointerPhase::Up | PointerPhase::Cancel | PointerPhase::Leave => {
                let (pointer, caption, control) = self.inner.accessibility.pressed?;
                if pointer != event.properties.id {
                    return None;
                }
                self.cancel_caption_press();
                if event.phase == PointerPhase::Up
                    && self.inner.caption_at(point) == Some((caption, control))
                {
                    self.inner.set_focus(Some(control));
                    self.apply_widget_action(control, |widget| widget.activate());
                    self.needs_paint = true;
                    Some(EventResult::REBUILD)
                } else {
                    Some(EventResult::HANDLED)
                }
            }
            _ => None,
        }
    }
}
