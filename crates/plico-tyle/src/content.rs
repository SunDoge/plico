use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hash, Hasher},
};

use plico_tree::prelude::*;
use tyle::Tyle;

use crate::{MAX_DEPTH, MAX_NODES, ScriptError};

#[derive(Tyle)]
pub(crate) enum UiKind {
    Column,
    Row,
    Scroll,
    Spacer,
    Divider,
    Checkbox {
        label: String,
        checked: bool,
        action: String,
    },
    Switch {
        label: String,
        checked: bool,
        action: String,
    },
    Text {
        content: String,
    },
    Button {
        label: String,
        action: String,
    },
}

impl UiKind {
    fn is_layout(&self) -> bool {
        matches!(self, Self::Column | Self::Row | Self::Scroll)
    }
}

#[derive(Tyle)]
pub(crate) enum UiProperty {
    Gap(f32),
    Padding(f32),
    Width(f32),
    Height(f32),
    WidthFull,
    HeightFull,
    Radius(f32),
    Grow(f32),
    FontSize(f32),
    Weight(u16),
    Background(UiColor),
    Foreground(UiColor),
    Align(UiAlign),
    Justify(UiJustify),
    Primary,
    Ghost,
    Disabled(bool),
}

#[derive(Tyle, Clone, Copy)]
pub(crate) enum UiColor {
    Foreground,
    Surface,
    Accent,
    Muted,
    Panel,
    Control,
    Selection,
    Border,
    Success,
    Warning,
    Danger,
    Info,
    Rgba(u32),
}

impl From<UiColor> for Color {
    fn from(value: UiColor) -> Self {
        match value {
            UiColor::Foreground => Self::Foreground,
            UiColor::Surface => Self::Surface,
            UiColor::Accent => Self::Accent,
            UiColor::Muted => Self::Muted,
            UiColor::Panel => Self::Panel,
            UiColor::Control => Self::Control,
            UiColor::Selection => Self::Selection,
            UiColor::Border => Self::Border,
            UiColor::Success => Self::Success,
            UiColor::Warning => Self::Warning,
            UiColor::Danger => Self::Danger,
            UiColor::Info => Self::Info,
            UiColor::Rgba(value) => Self::Rgba(value),
        }
    }
}

#[derive(Tyle, Clone, Copy)]
pub(crate) enum UiAlign {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}
impl From<UiAlign> for Align {
    fn from(value: UiAlign) -> Self {
        match value {
            UiAlign::Start => Self::Start,
            UiAlign::Center => Self::Center,
            UiAlign::End => Self::End,
            UiAlign::Stretch => Self::Stretch,
            UiAlign::Baseline => Self::Baseline,
        }
    }
}

#[derive(Tyle, Clone, Copy)]
pub(crate) enum UiJustify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
}
impl From<UiJustify> for Justify {
    fn from(value: UiJustify) -> Self {
        match value {
            UiJustify::Start => Self::Start,
            UiJustify::Center => Self::Center,
            UiJustify::End => Self::End,
            UiJustify::SpaceBetween => Self::SpaceBetween,
            UiJustify::SpaceAround => Self::SpaceAround,
            UiJustify::SpaceEvenly => Self::SpaceEvenly,
            UiJustify::Stretch => Self::Stretch,
        }
    }
}

#[derive(Tyle)]
pub(crate) struct UiBuilder {
    kind: UiKind,
    properties: Vec<UiProperty>,
}

enum Declaration {
    Builtin(UiBuilder),
    Native(usize, crate::native::Props),
}

struct Node {
    key: u64,
    declaration: Declaration,
    children: Vec<usize>,
}

#[derive(Default)]
pub(crate) struct Content {
    nodes: Vec<Node>,
    roots: Vec<usize>,
}

enum Scope {
    Parent(usize),
    Key(u64),
}

#[derive(Default)]
pub(crate) struct ContentBuilder {
    content: Content,
    scopes: Vec<Scope>,
    keys: HashSet<(Option<usize>, u64)>,
}

impl ContentBuilder {
    fn identity(&self, site: u64) -> u64 {
        let mut hasher = DefaultHasher::new();
        for scope in &self.scopes {
            if let Scope::Key(key) = scope {
                key.hash(&mut hasher);
            }
        }
        site.hash(&mut hasher);
        hasher.finish()
    }

    pub(crate) fn declare(
        &mut self,
        site: u64,
        declaration: UiBuilder,
        container: bool,
    ) -> Result<(), ScriptError> {
        if container && !declaration.kind.is_layout() {
            return Err(ScriptError::invalid(
                "a leaf widget cannot contain children",
            ));
        }
        declaration.validate()?;
        self.push(site, Declaration::Builtin(declaration), container)
    }

    pub(crate) fn native(
        &mut self,
        site: u64,
        index: usize,
        key: &str,
        props: crate::native::Props,
    ) -> Result<(), ScriptError> {
        let mut hash = DefaultHasher::new();
        index.hash(&mut hash);
        if key.is_empty() {
            site.hash(&mut hash);
        } else {
            key.hash(&mut hash);
        }
        self.push(hash.finish(), Declaration::Native(index, props), false)
    }

    fn push(
        &mut self,
        site: u64,
        declaration: Declaration,
        container: bool,
    ) -> Result<(), ScriptError> {
        if self.content.nodes.len() >= MAX_NODES || self.scopes.len() >= MAX_DEPTH {
            return Err(ScriptError::invalid("UI declaration limit exceeded"));
        }

        let parent = self.scopes.iter().rev().find_map(|scope| match scope {
            Scope::Parent(index) => Some(*index),
            Scope::Key(_) => None,
        });
        let key = self.identity(site);
        if !self.keys.insert((parent, key)) {
            return Err(ScriptError::invalid(
                "duplicate component identity; use keyed() for dynamic lists",
            ));
        }
        let index = self.content.nodes.len();
        self.content.nodes.push(Node {
            key,
            declaration,
            children: Vec::new(),
        });
        if let Some(parent) = parent {
            self.content.nodes[parent].children.push(index);
        } else {
            self.content.roots.push(index);
        }
        if container {
            self.scopes.push(Scope::Parent(index));
        }
        Ok(())
    }

    pub(crate) fn keyed(&mut self, site: u64, key: &str) -> Result<(), ScriptError> {
        if self.scopes.len() >= MAX_DEPTH {
            return Err(ScriptError::invalid("UI scope limit exceeded"));
        }
        let mut hasher = DefaultHasher::new();
        self.identity(site).hash(&mut hasher);
        key.hash(&mut hasher);
        self.scopes.push(Scope::Key(hasher.finish()));
        Ok(())
    }

    pub(crate) fn close(&mut self) -> Result<(), ScriptError> {
        self.scopes
            .pop()
            .ok_or_else(|| ScriptError::invalid("unbalanced UI scope"))?;
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<Content, ScriptError> {
        if !self.scopes.is_empty() {
            return Err(ScriptError::invalid("unclosed UI scope"));
        }
        Ok(self.content)
    }
}

impl UiBuilder {
    fn validate(&self) -> Result<(), ScriptError> {
        let layout = self.kind.is_layout();
        let button = matches!(self.kind, UiKind::Button { .. });
        let text = matches!(self.kind, UiKind::Text { .. });
        let toggle = matches!(self.kind, UiKind::Checkbox { .. } | UiKind::Switch { .. });
        for property in &self.properties {
            let valid = match property {
                UiProperty::Gap(value)
                | UiProperty::Padding(value)
                | UiProperty::Radius(value)
                | UiProperty::Grow(value) => layout && value.is_finite() && *value >= 0.,
                UiProperty::Width(value) | UiProperty::Height(value) => {
                    (layout || button) && value.is_finite() && *value >= 0.
                }
                UiProperty::WidthFull | UiProperty::HeightFull => layout || button,
                UiProperty::FontSize(value) => {
                    (text || button || toggle) && value.is_finite() && *value > 0.
                }
                UiProperty::Weight(value) => (text || button) && (1..=1000).contains(value),
                UiProperty::Background(_) | UiProperty::Align(_) | UiProperty::Justify(_) => layout,
                UiProperty::Foreground(_) => text,
                UiProperty::Primary | UiProperty::Ghost => button,
                UiProperty::Disabled(_) => button || toggle,
            };
            if !valid {
                return Err(ScriptError::invalid("invalid widget style property"));
            }
        }
        Ok(())
    }
}

macro_rules! apply_layout {
    ($builder:expr, $properties:expr) => {{
        let mut layout = $builder;
        for property in $properties {
            layout = match property {
                UiProperty::Gap(value) => layout.gap(*value),
                UiProperty::Padding(value) => layout.padding(*value),
                UiProperty::Width(value) => layout.width(*value),
                UiProperty::Height(value) => layout.height(*value),
                UiProperty::WidthFull => layout.width_full(),
                UiProperty::HeightFull => layout.height_full(),
                UiProperty::Radius(value) => layout.radius(*value),
                UiProperty::Grow(value) => layout.grow(*value),
                UiProperty::Background(value) => layout.background((*value).into()),
                UiProperty::Align(value) => layout.align((*value).into()),
                UiProperty::Justify(value) => layout.justify((*value).into()),
                _ => unreachable!("validated layout property"),
            };
        }
        layout
    }};
}

impl Content {
    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    pub(crate) fn show(
        &self,
        ui: &mut Ui<'_>,
        native: &mut crate::NativeComponents,
        actions: &mut Vec<String>,
    ) {
        self.show_children(ui, &self.roots, native, actions);
    }

    #[rustfmt::skip]
    fn show_children(
        &self,
        ui: &mut Ui<'_>,
        indices: &[usize],
        native: &mut crate::NativeComponents,
        actions: &mut Vec<String>,
    ) {
        for &index in indices {
            let node = &self.nodes[index];
            let declaration = match &node.declaration {
                Declaration::Native(index, props) => {
                    actions.extend(ui.__with_component_site(node.key, |ui| {
                        native.show(*index, ui, props.as_ref())
                    }));
                    continue;
                }
                Declaration::Builtin(declaration) => declaration,
            };
            let properties = &declaration.properties;
            match &declaration.kind {
                UiKind::Column | UiKind::Row => {
                    let mut layout = if matches!(declaration.kind, UiKind::Column) { column() } else { row() }
                        .key(node.key);
                    layout = apply_layout!(layout, properties);
                    layout.show(ui, |ui| {
                        self.show_children(ui, &node.children, native, actions)
                    });
                }
                UiKind::Scroll => {
                    let scroll = apply_layout!(scroll().key(node.key), properties);
                    scroll.show(ui, |ui| {
                        self.show_children(ui, &node.children, native, actions)
                    });
                }
                UiKind::Spacer => {
                    spacer().key(node.key).show(ui);
                }
                UiKind::Divider => {
                    divider().key(node.key).show(ui);
                }
                UiKind::Checkbox {
                    label,
                    checked,
                    action: event,
                }
                | UiKind::Switch {
                    label,
                    checked,
                    action: event,
                } => {
                    let mut value = *checked;
                    let mut toggle = if matches!(declaration.kind, UiKind::Checkbox { .. }) {
                        checkbox(label, &mut value)
                    } else {
                        switch(label, &mut value)
                    };
                    for property in properties {
                        toggle = match property {
                            UiProperty::Disabled(disabled) => toggle.disabled(*disabled),
                            UiProperty::FontSize(size) => toggle.font_size(*size),
                            _ => unreachable!("validated toggle property"),
                        };
                    }
                    toggle.key(node.key).show(ui);
                    if value != *checked {
                        actions.push(event.clone());
                    }
                }
                UiKind::Text { content } => {
                    let mut label = text(content).key(node.key);
                    for property in properties {
                        label = match property {
                            UiProperty::FontSize(value) => label.font_size(*value),
                            UiProperty::Weight(value) => label.weight(*value),
                            UiProperty::Foreground(value) => label.color((*value).into()),
                            _ => unreachable!("validated text property"),
                        };
                    }
                    label.show(ui);
                }
                UiKind::Button {
                    label,
                    action: event,
                } => {
                    let mut control = button(label).key(node.key);
                    for property in properties {
                        control = match property {
                            UiProperty::Width(value) => control.width(*value),
                            UiProperty::Height(value) => control.height(*value),
                            UiProperty::FontSize(value) => control.font_size(*value),
                            UiProperty::Weight(value) => control.weight(*value),
                            UiProperty::WidthFull => control.width_full(),
                            UiProperty::HeightFull => control.height_full(),
                            UiProperty::Primary => control.primary(),
                            UiProperty::Ghost => control.ghost(),
                            UiProperty::Disabled(value) => control.disabled(*value),
                            _ => unreachable!("validated button property"),
                        };
                    }
                    if control.show(ui).clicked() {
                        actions.push(event.clone());
                    }
                }
            }
        }
    }
}
