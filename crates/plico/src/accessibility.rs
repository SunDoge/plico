//! Declarative names, help text and validation references following MyGO's
//! ui/form.go and ui/access.go (see third_party/mygo-LICENSE).
use crate::Changes;
use crate::{Capabilities, Display, Engine, Entity, Kind, UiContext, WidgetRole};
use std::{borrow::Cow, collections::HashMap};

#[derive(Clone, Copy)]
pub(crate) enum Relation {
    Label(Entity, Entity),
    Description(Entity, Entity),
    Error(Entity, Entity),
    Invalid(Entity, bool),
}

/// Explicit accessibility relationships for a live control.
#[derive(Default, PartialEq, Eq)]
pub struct AccessibilityRelations {
    pub labelled_by: Option<Entity>,
    pub described_by: Vec<Entity>,
    pub error_messages: Vec<Entity>,
    pub invalid: bool,
}

/// Text annotations attached directly to an accessible control.
#[derive(Default, PartialEq, Eq)]
pub struct AccessibilityMetadata {
    pub description: Option<String>,
    pub keyboard_shortcut: Option<String>,
    pub controls: Option<Entity>,
    pub set_membership: Option<(usize, usize)>,
}

#[derive(Default, PartialEq, Eq)]
struct Entry {
    relations: AccessibilityRelations,
    caption_target: Option<Entity>,
    caption_disabled: bool,
}

#[derive(Default)]
pub(crate) struct Accessibility {
    pub declarations: Vec<Relation>,
    entries: HashMap<Entity, Entry>,
    next: HashMap<Entity, Entry>,
}

impl Accessibility {
    pub(crate) fn relations(&self, entity: Entity) -> Option<&AccessibilityRelations> {
        self.entries.get(&entity).map(|entry| &entry.relations)
    }

    pub(crate) fn caption(&self, entity: Entity) -> Option<(Entity, bool)> {
        self.entries
            .get(&entity)
            .and_then(|entry| Some((entry.caption_target?, entry.caption_disabled)))
    }
}

impl Engine {
    pub(crate) fn apply_accessibility_relations(&mut self) {
        let relations = &mut self.accessibility;
        if relations.declarations.is_empty() && relations.entries.is_empty() {
            return;
        }
        for relation in relations.declarations.iter().copied() {
            match relation {
                Relation::Label(control, label) if self.nodes.get(control).is_some() => {
                    if self.nodes.get(label).is_some() {
                        relations
                            .next
                            .entry(control)
                            .or_default()
                            .relations
                            .labelled_by = Some(label);
                    }
                }
                Relation::Description(control, description)
                | Relation::Error(control, description)
                    if self.nodes.get(control).is_some()
                        && self.nodes.get(description).is_some() =>
                {
                    let target = &mut relations.next.entry(control).or_default().relations;
                    let sources = if matches!(relation, Relation::Error(..)) {
                        &mut target.error_messages
                    } else {
                        &mut target.described_by
                    };
                    if !sources.contains(&description) {
                        sources.push(description);
                    }
                }
                Relation::Invalid(control, invalid) if self.nodes.get(control).is_some() => {
                    relations.next.entry(control).or_default().relations.invalid = invalid;
                }
                _ => {}
            }
        }
        // Resolve both directions after the complete declaration. Only the
        // winning label names the control and receives its pointer action.
        for relation in relations.declarations.iter().copied() {
            let Relation::Label(control, label) = relation else {
                continue;
            };
            if relations
                .next
                .get(&control)
                .and_then(|entry| entry.relations.labelled_by)
                == Some(label)
            {
                let disabled = self
                    .nodes
                    .get(control)
                    .is_some_and(|node| node.style.disabled);
                let entry = relations.next.entry(label).or_default();
                entry.caption_target = Some(control);
                entry.caption_disabled = disabled;
            }
        }
        let new_entries = relations
            .next
            .keys()
            .filter(|entity| !relations.entries.contains_key(entity));
        for entity in relations.entries.keys().chain(new_entries).copied() {
            if relations.entries.get(&entity) == relations.next.get(&entity) {
                continue;
            }
            if let Some(node) = self.nodes.get_mut(entity) {
                node.pending_changes |= Changes::SEMANTICS | Changes::PAINT | Changes::HIT_TEST;
                let parent = node.identity.parent;
                if let Some(frame) = self.nodes.get_mut(parent)
                    && frame.style.input_field_focus
                {
                    frame.pending_changes |= Changes::PAINT;
                }
            }
        }
        std::mem::swap(&mut relations.entries, &mut relations.next);
        relations.next.clear();
    }

    /// Inspect explicit accessibility references resolved for this frame.
    pub fn accessibility_relations(&self, entity: Entity) -> Option<&AccessibilityRelations> {
        self.accessibility.relations(entity)
    }

    /// The authored name or text content of a description source.
    /// This never reads the value of an editable control.
    pub fn accessibility_reference_text(&self, entity: Entity) -> Option<Cow<'_, str>> {
        let root = self.nodes.get(entity)?;
        if let Some(name) = root.semantic_label.as_deref() {
            return Some(Cow::Borrowed(name));
        }
        if root.kind == Kind::Text && !root.text.is_empty() {
            return Some(Cow::Borrowed(&root.text));
        }
        fn append(engine: &Engine, entity: Entity, output: &mut String) {
            let Some(node) = engine.nodes.get(entity) else {
                return;
            };
            if let Some(name) = node
                .semantic_label
                .as_deref()
                .or_else(|| (node.kind == Kind::Text).then_some(node.text.as_str()))
                && !name.is_empty()
            {
                if !output.is_empty() {
                    output.push(' ');
                }
                output.push_str(name);
                return;
            }
            for &child in &node.children {
                append(engine, child, output);
            }
        }
        let mut text = String::new();
        for &child in &root.children {
            append(self, child, &mut text);
        }
        (!text.is_empty()).then_some(Cow::Owned(text))
    }
}

impl UiContext<'_> {
    /// Announce an update to assistive technology without moving keyboard focus.
    /// Call in response to an event, such as navigating to a new page.
    pub fn announce(&mut self, text: &str) {
        if !self.inherited.disabled {
            self.engine.announce(text);
        }
    }

    pub(crate) fn set_accessible_value(&mut self, value: Option<String>) {
        let values = &mut self.engine.accessible_values;
        if values.get(&self.parent) != value.as_ref() {
            if let Some(value) = value {
                values.insert(self.parent, value);
            } else {
                values.remove(&self.parent);
            }
            self.engine
                .nodes
                .get_mut(self.parent)
                .unwrap()
                .pending_changes |= Changes::SEMANTICS;
        }
    }

    pub(crate) fn set_active_descendant(&mut self, child: Option<Entity>) {
        self.set_control_active_descendant(self.parent, child);
    }

    pub(crate) fn set_control_active_descendant(&mut self, owner: Entity, child: Option<Entity>) {
        let nodes = &mut self.engine.active_descendants;
        if nodes.get(&owner).copied() == child {
            return;
        }
        if let Some(child) = child {
            nodes.insert(owner, child);
        } else {
            nodes.remove(&owner);
        }
        self.engine.nodes.get_mut(owner).unwrap().pending_changes |= Changes::SEMANTICS;
    }

    /// Return the first element declared directly by the closure and the
    /// closure's result. Use this to reference a visible label or a help block.
    pub fn capture_element<R>(
        &mut self,
        build: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> (Option<Entity>, R) {
        let start = self.engine.declaration_count();
        let result = build(self);
        let entity = self
            .engine
            .declarations_since(start)
            .find(|&entity| self.engine.parent(entity) == Some(self.parent));
        (entity, result)
    }

    /// Return the first focusable control or semantic control group declared
    /// by the closure. For composed inputs, this finds the native editor.
    pub fn capture_control<R>(
        &mut self,
        build: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> (Option<Entity>, R) {
        let start = self.engine.declaration_count();
        let result = build(self);
        (self.first_accessible_control(start), result)
    }

    /// Name a control from a separate caption and route caption clicks to it.
    /// The two elements may be declared in either order.
    pub fn labelled_by(
        &mut self,
        control: impl Into<Option<Entity>>,
        label: impl Into<Option<Entity>>,
    ) {
        if let (Some(control), Some(label)) = (control.into(), label.into())
            && control != label
        {
            self.engine
                .accessibility
                .declarations
                .push(Relation::Label(control, label));
        }
    }

    /// Add a help source, preserving the order of successive descriptions.
    pub fn described_by(
        &mut self,
        control: impl Into<Option<Entity>>,
        description: impl Into<Option<Entity>>,
    ) {
        if let (Some(control), Some(description)) = (control.into(), description.into())
            && control != description
        {
            self.engine
                .accessibility
                .declarations
                .push(Relation::Description(control, description));
        }
    }

    /// Link an error source that is announced while the control is invalid.
    /// Register errors independently of whether their control is invalid yet.
    pub fn error_message(
        &mut self,
        control: impl Into<Option<Entity>>,
        message: impl Into<Option<Entity>>,
    ) {
        if let (Some(control), Some(message)) = (control.into(), message.into())
            && control != message
        {
            self.engine
                .accessibility
                .declarations
                .push(Relation::Error(control, message));
        }
    }

    /// Mark a control invalid for this declaration. Text editors use the
    /// danger border, and linked error messages become part of its description.
    pub fn set_invalid(&mut self, control: impl Into<Option<Entity>>, invalid: bool) {
        if let Some(control) = control.into() {
            self.engine
                .accessibility
                .declarations
                .push(Relation::Invalid(control, invalid));
        }
    }

    pub(crate) fn first_accessible_control(&self, start: usize) -> Option<Entity> {
        self.engine.declarations_since(start).find(|&candidate| {
            let Some(node) = self.engine.node(candidate) else {
                return false;
            };
            let focusable = (node.style.tab_stop
                && (node.kind.capabilities().contains(Capabilities::FOCUS)
                    || node.style.layout.focus_target))
                || matches!(
                    node.style.role,
                    Some(
                        WidgetRole::RadioGroup
                            | WidgetRole::Toolbar
                            | WidgetRole::List
                            | WidgetRole::ListBox
                            | WidgetRole::Table
                            | WidgetRole::Tree
                            | WidgetRole::TabList
                    )
                );
            if !focusable {
                return false;
            }
            for entity in
                std::iter::successors(Some(candidate), |&entity| self.engine.parent(entity))
            {
                if entity == self.parent {
                    return true;
                }
                if self.engine.node(entity).is_none_or(|node| {
                    node.style.layout.display == Display::None || node.style.semantic_hidden
                }) {
                    return false;
                }
            }
            false
        })
    }
}
