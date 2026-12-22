pub(crate) mod memo;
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
    Each {
        item_height: f32,
        height: f32,
    },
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
    Shrink(f32),
    PaddingX(f32),
    Border {
        width: f32,
        color: UiColor,
    },
    Shadow {
        color: UiColor,
        x: f32,
        y: f32,
        blur: f32,
        opacity: f32,
    },
    LineHeight(f32),
    Ellipsis(bool),
    HoverBackground(UiColor),
    PressedBackground(UiColor),
    Expanded(bool),
    Tooltip(String),
    ToggleState(bool),
    AriaLabel(String),
}

// Only expose the native variants supported by the script API. Declaration order
// determines Tyle's variant indices, so keep the conversion beside the declaration.
macro_rules! ui_enum {
    ($script:ident => $native:ident { $($variant:ident $(($arg:ident: $ty:ty))?),+ $(,)? }) => {
        #[derive(Tyle, Clone, Copy)]
        pub(crate) enum $script {
            $($variant $(($ty))?,)+
        }

        impl From<$script> for $native {
            fn from(value: $script) -> Self {
                match value {
                    $($script::$variant $(($arg))? => Self::$variant $(($arg))?,)+
                }
            }
        }
    };
}

ui_enum!(UiColor => Color {
    Foreground, Surface, Accent, Muted, Panel, Control, Selection, Border,
    Success, Warning, Danger, Info, Rgba(value: u32), ControlHover, ControlPressed, AccentHover, AccentPressed,
});
ui_enum!(UiAlign => Align { Start, Center, End, Stretch, Baseline });
ui_enum!(UiJustify => Justify {
    Start, Center, End, SpaceBetween, SpaceAround, SpaceEvenly, Stretch,
});

#[derive(Tyle)]
pub(crate) struct UiBuilder {
    kind: UiKind,
    properties: Vec<UiProperty>,
}

enum Declaration {
    Shared(std::sync::Arc<Fragment>, usize),
    Builtin(UiBuilder),
    Native(usize, usize),
}

struct Node {
    key: u64,
    declaration: Declaration,
    children: Vec<usize>,
}

#[derive(Default)]
pub(crate) struct Content {
    tree: Fragment,
    props: Vec<crate::native::Props>,
}

#[derive(Default)]
struct Fragment {
    nodes: Vec<Node>,
    roots: Vec<usize>,
}

// Physical indices can be reused when a memo is frozen. Duplicate checks
// use the monotonically increasing declaration number instead.
type Parent = (usize, usize);

impl Fragment {
    fn children_mut(&mut self, parent: Option<Parent>) -> &mut Vec<usize> {
        match parent {
            Some((index, _)) => &mut self.nodes[index].children,
            None => &mut self.roots,
        }
    }

    fn append(&mut self, parent: Option<Parent>, key: u64, declaration: Declaration) -> usize {
        let index = self.nodes.len();
        self.nodes.push(Node {
            key,
            declaration,
            children: Vec::new(),
        });
        self.children_mut(parent).push(index);
        index
    }
}

enum Scope {
    Parent(Parent),
    Key(u64),
}

#[derive(Default)]
pub(crate) struct ContentBuilder {
    pub memos: crate::memo::Memos,
    content: Content,
    count: usize,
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

    fn memo_identity(&self, site: u64) -> u64 {
        let mut hash = DefaultHasher::new();
        self.identity(site).hash(&mut hash);
        for scope in &self.scopes {
            if let Scope::Parent(index) = scope {
                self.content.tree.nodes[index.0].key.hash(&mut hash);
            }
        }
        hash.finish()
    }

    pub(crate) fn declare(
        &mut self,
        site: u64,
        declaration: UiBuilder,
        container: bool,
    ) -> Result<(), ScriptError> {
        if container
            && !declaration.kind.is_layout()
            && !matches!(declaration.kind, UiKind::Each { .. })
        {
            return Err(ScriptError::invalid(
                "a leaf widget cannot contain children",
            ));
        }
        declaration.validate()?;
        let declaration = Declaration::Builtin(declaration);
        self.push(site, declaration, container)
    }

    pub(crate) fn native(
        &mut self,
        container: bool,
        site: u64,
        index: usize,
        key: &str,
        props: crate::native::Props,
    ) -> Result<(), ScriptError> {
        let slot = self.content.props.len();
        self.content.props.push(props);
        let mut hash = DefaultHasher::new();
        index.hash(&mut hash);
        if key.is_empty() {
            site.hash(&mut hash);
        } else {
            key.hash(&mut hash);
        }
        self.push(hash.finish(), Declaration::Native(index, slot), container)
    }

    fn parent(&self) -> Option<Parent> {
        self.scopes.iter().rev().find_map(|scope| match scope {
            Scope::Parent(index) => Some(*index),
            Scope::Key(_) => None,
        })
    }

    fn register(&mut self, parent: Option<Parent>, key: u64) -> Result<(), ScriptError> {
        if !self.keys.insert((parent.map(|p| p.1), key)) {
            return Err(ScriptError::invalid(
                "duplicate component identity; use keyed() for dynamic lists",
            ));
        }
        Ok(())
    }

    fn push(
        &mut self,
        site: u64,
        declaration: Declaration,
        container: bool,
    ) -> Result<(), ScriptError> {
        if self.count >= MAX_NODES || self.scopes.len() >= MAX_DEPTH {
            return Err(ScriptError::invalid("UI declaration limit exceeded"));
        }

        let parent = self.parent();
        let key = self.identity(site);
        self.register(parent, key)?;
        self.count += 1;
        let index = self.content.tree.append(parent, key, declaration);
        if container {
            self.scopes.push(Scope::Parent((index, self.count)));
        }
        Ok(())
    }

    pub(crate) fn keyed(&mut self, site: u64, key: &str) -> Result<(), ScriptError> {
        let mut hasher = DefaultHasher::new();
        self.identity(site).hash(&mut hasher);
        key.hash(&mut hasher);
        let key = hasher.finish();
        if self.scopes.len() >= MAX_DEPTH {
            return Err(ScriptError::invalid("UI scope limit exceeded"));
        }
        self.scopes.push(Scope::Key(key));
        Ok(())
    }

    pub(crate) fn close(&mut self) -> Result<(), ScriptError> {
        self.scopes
            .pop()
            .ok_or_else(|| ScriptError::invalid("unbalanced UI scope"))?;
        self.finish_memo()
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
        if let UiKind::Each {
            item_height,
            height,
        } = self.kind
            && !(item_height.is_finite() && item_height > 0. && height.is_finite() && height > 0.)
        {
            return Err(ScriptError::invalid(
                "list dimensions must be finite and positive",
            ));
        }
        let layout = self.kind.is_layout();
        let button = matches!(self.kind, UiKind::Button { .. });
        let text = matches!(self.kind, UiKind::Text { .. });
        let toggle = matches!(self.kind, UiKind::Checkbox { .. } | UiKind::Switch { .. });
        for property in &self.properties {
            let valid = match property {
                UiProperty::Gap(value) | UiProperty::Padding(value) | UiProperty::Shrink(value) => {
                    layout && value.is_finite() && *value >= 0.
                }
                UiProperty::Radius(value)
                | UiProperty::Border { width: value, .. }
                | UiProperty::PaddingX(value) => {
                    (layout || button) && value.is_finite() && *value >= 0.
                }
                UiProperty::Grow(value) => (layout || text) && value.is_finite() && *value >= 0.,
                UiProperty::LineHeight(value) => text && value.is_finite() && *value > 0.,
                UiProperty::Ellipsis(_) => text,
                UiProperty::Shadow {
                    x,
                    y,
                    blur,
                    opacity,
                    ..
                } => {
                    layout
                        && x.is_finite()
                        && y.is_finite()
                        && blur.is_finite()
                        && *blur >= 0.
                        && (0.0..=1.0).contains(opacity)
                }
                UiProperty::Width(value) | UiProperty::Height(value) => {
                    (layout || button) && value.is_finite() && *value >= 0.
                }
                UiProperty::WidthFull | UiProperty::HeightFull => layout || button,
                UiProperty::FontSize(value) => {
                    (text || button || toggle) && value.is_finite() && *value > 0.
                }
                UiProperty::Weight(value) => (text || button) && (1..=1000).contains(value),
                UiProperty::Background(_) => layout || button,
                UiProperty::Align(_) | UiProperty::Justify(_) => layout,
                UiProperty::Foreground(_) => text || button,
                UiProperty::HoverBackground(_)
                | UiProperty::PressedBackground(_)
                | UiProperty::Expanded(_)
                | UiProperty::Tooltip(_)
                | UiProperty::ToggleState(_)
                | UiProperty::AriaLabel(_) => button,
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
                UiProperty::PaddingX(value) => layout.padding_x(*value),
                UiProperty::Shrink(value) => layout.shrink(*value),
                UiProperty::Border { width, color } => layout.border(*width, (*color).into()),
                UiProperty::Shadow {
                    color,
                    x,
                    y,
                    blur,
                    opacity,
                } => layout.elevation(Elevation {
                    contact: Some(plico::BoxShadow {
                        color: (*color).into(),
                        offset_x: *x,
                        offset_y: *y,
                        blur: *blur,
                        spread: 0.,
                        opacity: *opacity,
                    }),
                    ambient: None,
                }),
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
        self.tree.roots.is_empty()
    }

    pub(crate) fn show(
        &self,
        ui: &mut Ui<'_>,
        native: &mut crate::NativeComponents,
        actions: &mut Vec<String>,
    ) {
        self.show_children(ui, &self.tree, &self.tree.roots, native, actions);
    }

    #[rustfmt::skip]
    fn show_children(
        &self,
        ui: &mut Ui<'_>,
        tree: &Fragment,
        indices: &[usize],
        native: &mut crate::NativeComponents,
        actions: &mut Vec<String>,
    ) {
        for &index in indices {
            let node = &tree.nodes[index];
            let declaration = match &node.declaration {
                Declaration::Native(index, props) => {
                    let props = self.props[*props].as_ref();
                    let action = ui.__with_component_site(node.key, |ui| {
                        if let Some(render) = native.container(*index) {
                            render(ui, props, &mut |ui| {
                                self.show_children(ui, tree, &node.children, native, actions)
                            })
                        } else {
                            native.show(*index, ui, props)
                        }
                    });
                    actions.extend(action);
                    continue;
                }
                Declaration::Builtin(declaration) => declaration,
                Declaration::Shared(fragment, root) => {
                    self.show_children(ui, fragment, std::slice::from_ref(root), native, actions);
                    continue;
                }
            };
            let properties = &declaration.properties;
            match &declaration.kind {
                UiKind::Column | UiKind::Row => {
                    let mut layout = if matches!(declaration.kind, UiKind::Column) { column() } else { row() }
                        .key(node.key);
                    layout = apply_layout!(layout, properties);
                    layout.show(ui, |ui| {
                        self.show_children(ui, tree, &node.children, native, actions)
                    });
                }
                UiKind::Each {
                    item_height,
                    height,
                } => {
                    ui.__with_component_site(node.key, |ui| {
                        each(&node.children).key(|&index| tree.nodes[index].key).item_height(*item_height)
                            .height(*height).show(ui, |ui, index| {
                            self.show_children(ui, tree, std::slice::from_ref(index), native, actions);
                        });
                    });
                }
                UiKind::Scroll => {
                    let scroll = apply_layout!(scroll().key(node.key), properties);
                    scroll.show(ui, |ui| {
                        self.show_children(ui, tree, &node.children, native, actions)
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
                            UiProperty::Grow(value) => label.grow(*value),
                            UiProperty::LineHeight(value) => label.line_height(*value),
                            UiProperty::Ellipsis(value) => label.ellipsis(*value),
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
                            UiProperty::PaddingX(value) => control.padding_x(*value),
                            UiProperty::Radius(value) => control.radius(*value),
                            UiProperty::Foreground(value) => control.text_color((*value).into()),
                            UiProperty::Background(value) => control.background((*value).into()),
                            UiProperty::HoverBackground(value) => {
                                control.hover_background((*value).into())
                            }
                            UiProperty::PressedBackground(value) => {
                                control.pressed_background((*value).into())
                            }
                            UiProperty::Border { width, color } => {
                                control.border(*width, (*color).into())
                            }
                            UiProperty::Expanded(value) => control.aria_expanded(*value),
                            UiProperty::Tooltip(value) => control.tooltip(value.as_str()),
                            UiProperty::AriaLabel(value) => control.aria_label(value.as_str()),
                            UiProperty::ToggleState(value) => control.toggle_state(*value),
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
