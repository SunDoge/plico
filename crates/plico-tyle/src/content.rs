pub(crate) mod memo;
use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hash, Hasher},
};

use plico::ImageFit;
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
    Grid,
    Box,
    Input {
        label: String,
        value: String,
        prefix: String,
    },
}

mod effects;
mod field;
mod properties;
mod rich_text;
pub(crate) use properties::UiProperty;
#[cfg(feature = "compiler")]
pub(crate) use properties::ui_api;
#[cfg(feature = "packages")]
pub(crate) use properties::{emit_builders, identifiers};

// Only expose the native variants supported by the script API. Declaration order
// determines Tyle's variant indices, so keep the conversion beside the declaration.
macro_rules! ui_enum {
    ($script:ident => $native:ident { $($variant:ident $(($arg:ident: $ty:ty))?),+ $(,)? }) => {
        #[derive(Tyle, Clone, Copy)]
        pub(crate) enum $script {
            $($variant $(($ty))?,)+
        }

        impl $script {
            pub(super) fn native(&self) -> $native { (*self).into() }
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

ui_enum!(UiImageFit => ImageFit { Contain, Cover, FillBox, ScaleDown, NaturalSize });

mod values;
#[cfg(feature = "compiler")]
pub(crate) use values::value_types;

ui_enum!(UiColor => Color {
    Foreground, Surface, Accent, Muted, Panel, Control, Selection, Border,
    Success, Warning, Danger, Info, Rgba(value: u32), ControlHover, ControlPressed, AccentHover, AccentPressed,
    Literal(value: u32), OnAccent, Focus,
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
    Builtin(UiBuilder, bool, Option<Box<rich_text::Decorations>>),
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
        mut declaration: UiBuilder,
        container: bool,
    ) -> Result<(), ScriptError> {
        if container
            && !declaration.kind.is_layout()
            && !matches!(
                declaration.kind,
                UiKind::Each { .. } | UiKind::Button { .. }
            )
        {
            return Err(ScriptError::invalid(
                "a leaf widget cannot contain children",
            ));
        }
        if matches!(declaration.kind, UiKind::Input { .. }) {
            return Err(ScriptError::invalid("text_input requires a native grant"));
        }
        declaration.validate()?;
        let decorations = match &declaration.kind {
            UiKind::Text { content } => {
                rich_text::Decorations::prepare(content, &mut declaration.properties)?
            }
            _ => None,
        };
        let declaration = Declaration::Builtin(declaration, container, decorations);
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
        if let Some(spec) = props.downcast_ref::<UiBuilder>() {
            if !matches!(spec.kind, UiKind::Input { .. }) {
                return Err(ScriptError::invalid("invalid input builder"));
            }
            spec.validate()?;
        }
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
        for property in &self.properties {
            let valid = property.supports(&self.kind)
                && match property {
                    UiProperty::PinnedRect { rest, shown } => {
                        plico::PinnedRect::new(rest.native(), shown.native()).is_some()
                    }
                    UiProperty::CustomTooltip { bounds, .. } => {
                        bounds.bounds().is_finite() && bounds.width > 0. && bounds.height > 0.
                    }
                    UiProperty::Gap(value)
                    | UiProperty::Padding(value)
                    | UiProperty::Shrink(value)
                    | UiProperty::Radius(value)
                    | UiProperty::Border { width: value, .. }
                    | UiProperty::PaddingX(value)
                    | UiProperty::Grow(value)
                    | UiProperty::Width(value)
                    | UiProperty::Height(value) => value.is_finite() && *value >= 0.,
                    UiProperty::LineHeight(value) | UiProperty::FontSize(value) => {
                        value.is_finite() && *value > 0.
                    }
                    UiProperty::Weight(value) => (1..=1000).contains(value),
                    UiProperty::Shadow {
                        x,
                        y,
                        blur,
                        opacity,
                        ..
                    } => {
                        x.is_finite()
                            && y.is_finite()
                            && blur.is_finite()
                            && *blur >= 0.
                            && (0.0..=1.0).contains(opacity)
                    }
                    UiProperty::MinWidth(value)
                    | UiProperty::MinHeight(value)
                    | UiProperty::MaxWidth(value)
                    | UiProperty::MaxHeight(value)
                    | UiProperty::WidthPercent(value)
                    | UiProperty::HeightPercent(value)
                    | UiProperty::PaddingY(value)
                    | UiProperty::PaddingLeft(value)
                    | UiProperty::PaddingRight(value)
                    | UiProperty::PaddingTop(value)
                    | UiProperty::PaddingBottom(value)
                    | UiProperty::Circle(value)
                    | UiProperty::Capsule(value)
                    | UiProperty::FlexBasis(value)
                    | UiProperty::Scale(value)
                    | UiProperty::Blur(value)
                    | UiProperty::ColumnGap(value)
                    | UiProperty::RowGap(value)
                    | UiProperty::StickyHeader(value) => value.is_finite() && *value >= 0.,
                    UiProperty::Size { width, height } => [width, height]
                        .into_iter()
                        .all(|v| v.is_finite() && *v >= 0.),
                    UiProperty::CornerSmoothing(value) | UiProperty::Opacity(value) => {
                        (0.0..=1.0).contains(value)
                    }
                    UiProperty::AspectRatio(value) => value.is_finite() && *value > 0.,
                    UiProperty::GridColumns(v)
                    | UiProperty::GridRows(v)
                    | UiProperty::GridAutoRows(v)
                    | UiProperty::GridAutoColumns(v) => {
                        v.len() <= 1024 && v.iter().all(|t| t.native().valid())
                    }
                    UiProperty::GridCell {
                        column_index,
                        row_index,
                    } => *column_index != 0 && *row_index != 0,
                    UiProperty::GridCellSpan {
                        column_index,
                        row_index,
                        columns,
                        rows,
                    } => *column_index != 0 && *row_index != 0 && *columns > 0 && *rows > 0,
                    UiProperty::ColumnSpan(span) => *span > 0,
                    UiProperty::LivePose {
                        x,
                        y,
                        scale,
                        motion,
                    } => {
                        x.is_finite()
                            && y.is_finite()
                            && scale.is_finite()
                            && *scale >= 0.
                            && motion.valid()
                    }
                    UiProperty::LiveOpacity { alpha, motion } => {
                        (0.0..=1.0).contains(alpha) && motion.valid()
                    }
                    UiProperty::Translate { x, y } | UiProperty::Absolute { x, y } => {
                        x.is_finite() && y.is_finite()
                    }
                    UiProperty::AbsoluteRight { right, top } => {
                        right.is_finite() && top.is_finite()
                    }
                    UiProperty::AbsoluteBottomRight { right, bottom } => {
                        right.is_finite() && bottom.is_finite()
                    }
                    UiProperty::ZoomedContent {
                        aspect_ratio,
                        zoom,
                        cross_position,
                    } => {
                        aspect_ratio.is_finite()
                            && *aspect_ratio > 0.
                            && zoom.is_finite()
                            && *zoom > 0.
                            && (0.0..=1.0).contains(cross_position)
                    }
                    UiProperty::AriaHeading(level) => (1..=6).contains(level),
                    UiProperty::OnInView { amount, margin, .. } => {
                        (0.0..=1.0).contains(amount)
                            && [margin.top, margin.right, margin.bottom, margin.left]
                                .into_iter()
                                .all(f32::is_finite)
                    }
                    UiProperty::PaddingEdges(edges) => edges.valid(),
                    UiProperty::RevealRange { start, end } => {
                        start.is_finite() && end.is_finite() && start <= end
                    }
                    UiProperty::RevealItem { index, extent } => {
                        *extent > 0. && ((*index as f32 + 1.) * extent).is_finite()
                    }
                    UiProperty::GridTemplate {
                        columns,
                        rows,
                        areas,
                    } => properties::template(columns, rows, areas).valid(),
                    UiProperty::FocusRingOffset(value)
                    | UiProperty::Margin(value)
                    | UiProperty::MarginX(value)
                    | UiProperty::MarginY(value)
                    | UiProperty::MarginTop(value)
                    | UiProperty::MarginBottom(value)
                    | UiProperty::MarginLeft(value)
                    | UiProperty::MarginRight(value)
                    | UiProperty::ScrollTo(value)
                    | UiProperty::ScrollBy(value) => value.is_finite(),
                    UiProperty::AnimateStyle(motion) | UiProperty::AnimateLayout(motion) => {
                        motion.valid()
                    }
                    _ => true,
                };
            if !valid {
                return Err(ScriptError::invalid("invalid widget style property"));
            }
        }
        Ok(())
    }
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
            let (declaration, container, decorations) = match &node.declaration {
                Declaration::Native(index, props) => {
                    let props = self.props[*props].as_ref();
                    let action = ui.__with_component_site(node.key, |ui| {
                        if let Some(render) = native.container(*index) {
                            render(ui, props, &mut |ui| {
                                self.show_children(ui, tree, &node.children, native, actions)
                            })
                        } else {
                            native.show(*index, ui, props, actions)
                        }
                    });
                    actions.extend(action);
                    continue;
                }
                Declaration::Builtin(declaration, container, decorations) => {
                    (declaration, *container, decorations)
                }
                Declaration::Shared(fragment, root) => {
                    self.show_children(ui, fragment, std::slice::from_ref(root), native, actions);
                    continue;
                }
            };
            let properties = &declaration.properties;
            match &declaration.kind {
                UiKind::Input { .. } => unreachable!("inputs use native registration"),
                UiKind::Column | UiKind::Row => {
                    let layout = if matches!(declaration.kind, UiKind::Column) {
                        column()
                    } else {
                        row()
                    }
                    .key(node.key);
                    let layout = UiProperty::apply_layout(properties, layout);
                    let layout = effects::live(ui, node.key, properties, layout);
                    let (id, result) = layout.show_id(ui, |ui| {
                        effects::within(ui, properties, actions);
                        self.show_children(ui, tree, &node.children, native, actions)
                    });
                    effects::after_mount(ui, node.key, id, properties, actions);
                    effects::observe(ui, node.key, properties, result.response, actions);
                }
                UiKind::Each {
                    item_height,
                    height,
                } => {
                    ui.__with_component_site(node.key, |ui| {
                        each(&node.children)
                            .key(|&index| tree.nodes[index].key)
                            .item_height(*item_height)
                            .height(*height)
                            .show(ui, |ui, index| {
                                self.show_children(
                                    ui,
                                    tree,
                                    std::slice::from_ref(index),
                                    native,
                                    actions,
                                );
                            });
                    });
                }
                UiKind::Scroll => {
                    let scroll = UiProperty::apply_scroll(properties, scroll().key(node.key));
                    let response =
                        scroll.show_with_viewport_response(ui, |ui, offset, max, back| {
                            self.show_children(ui, tree, &node.children, native, actions);
                            (offset, max, back)
                        });
                    effects::scroll(
                        ui,
                        node.key,
                        properties,
                        response.inner,
                        response.response.clicked(),
                        actions,
                    );
                }
                UiKind::Grid => {
                    UiProperty::apply_grid(properties, grid().key(node.key)).show(ui, |ui| {
                        self.show_children(ui, tree, &node.children, native, actions)
                    });
                }
                UiKind::Spacer | UiKind::Divider | UiKind::Box => {
                    let leaf = match declaration.kind {
                        UiKind::Spacer => spacer(),
                        UiKind::Divider => divider(),
                        _ => box_(),
                    };
                    UiProperty::apply_box(properties, leaf.key(node.key)).show(ui);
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
                    let toggle = if matches!(declaration.kind, UiKind::Checkbox { .. }) {
                        checkbox(label, &mut value)
                    } else {
                        switch(label, &mut value)
                    };
                    UiProperty::apply_toggle(properties, toggle)
                        .key(node.key)
                        .show(ui);
                    if value != *checked {
                        actions.push(event.clone());
                    }
                }
                UiKind::Text { content } => {
                    let mut paragraph =
                        UiProperty::apply_text(properties, text(content).key(node.key));
                    if let Some(rich) = decorations {
                        paragraph = paragraph
                            .spans(&rich.spans)
                            .highlights(&rich.highlights)
                            .inline_links(&rich.links);
                    }
                    let (id, link) = paragraph.show_with_links(ui);
                    if let Some(plico::InlineLinkActivation::Destination(action)) = link {
                        actions.push(action);
                    }
                    effects::after_mount(ui, node.key, id, properties, actions);
                }
                UiKind::Button {
                    label,
                    action: event,
                } => {
                    let base = if container {
                        button_base(label)
                    } else {
                        button(label)
                    };
                    let control = UiProperty::apply_button(properties, base.key(node.key));
                    let (id, response) = if container {
                        let (id, inner) = control.show_children_id(ui, |ui| {
                            self.show_children(ui, tree, &node.children, native, actions)
                        });
                        (id, inner.response)
                    } else {
                        control.show_id(ui)
                    };
                    effects::after_mount(ui, node.key, id, properties, actions);
                    effects::observe(ui, node.key, properties, response, actions);
                    if response.clicked() {
                        for property in properties {
                            if let UiProperty::OnActivate(command) = property {
                                command.activate(ui);
                            }
                        }
                        actions.push(event.clone());
                    }
                }
            }
        }
    }
}
