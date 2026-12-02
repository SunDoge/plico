//! Hierarchical tree rows and child groups, following MyGO ui/tree.go
//! at 74c3f26d8725e839a611e7ce0ef38388a906db20.
use crate::prelude::*;
use crate::{Key, WidgetRole, icons};
use std::borrow::Cow;

/// A tree (MyGO `Tree`): a column with the tree role holding the items
/// `content` declares, flush with the left edge. Items report their clicks;
/// nothing in the tree is chosen or opened by itself.
///
/// ```text
/// tree(cx, |cx| {
///     tree_item(cx, "src", chosen == "src", Some(&mut src_open), 0, |cx| {
///         tree_item(cx, "main.go", chosen == "main.go", None, 1, |_| {});
///     });
/// });
/// ```
pub fn tree(cx: &mut UiContext, content: impl FnOnce(&mut UiContext)) {
    tree_base(cx).gap(0.).width_percent(100.).children(content);
}

/// One row of a [`tree`] (MyGO `TreeItem`): a disclosure arrow for branches,
/// then a selectable label. `depth` is 0 at the top and one deeper per level,
/// indenting the row by 16 logical pixels. `open` makes a branch: its arrow
/// toggles the value and `content` is declared only while it is true. A leaf
/// passes `None` and no content.
///
/// The full row carries the tree-item role and its selected state; branches also
/// report `expanded`. The arrow remains a pointer-activated subcontrol but is
/// excluded from sequential focus, so the row is the tree's only keyboard
/// stop. Up/Down/Home/End traverse visible rows, Right opens or enters a branch,
/// Left closes or returns to its parent, and buffered typing selects by prefix.
///
/// Returns the row's response so the caller can choose on
/// [`crate::Response::clicked`].
pub fn tree_item(
    cx: &mut UiContext,
    label: &str,
    selected: bool,
    open: Option<&mut bool>,
    depth: usize,
    content: impl FnOnce(&mut UiContext),
) -> crate::Response {
    let m = cx.theme().metrics;
    let mut open = open;
    let direction = cx.direction();
    let inset = m.space(1) as f32 + depth as f32 * m.space(4) as f32;
    let end = m.space(2) as f32;
    let mut item = button_base(cx, label)
        .width_percent(100.)
        .height(m.space(7))
        .min_width(0.)
        .padding_edges(crate::Edges::logical(
            direction,
            px(0.),
            px(end),
            px(0.),
            px(inset),
        ))
        .justify(Justify::Start)
        .align(Align::Center)
        .gap(m.spacing as f32 * 0.5)
        .radius(m.radius as f32)
        .tree_depth(depth)
        .selected(selected)
        .semantic_role(WidgetRole::TreeItem)
        .color(if selected {
            Color::OnAccent
        } else {
            Color::Foreground
        })
        .hover_background(if selected {
            Color::Accent
        } else {
            Color::ControlHover
        })
        .pressed_background(if selected {
            Color::Accent
        } else {
            Color::ControlPressed
        });
    if selected {
        item = item.background(Color::Accent);
    }
    if let Some(open) = open.as_deref_mut() {
        item = item.tree_branch(open);
    }
    let response = item
        .children(|cx| {
            if let Some(open) = open.as_deref_mut() {
                let arrow = cx
                    .tree_row_action(if *open { "Collapse" } else { "Expand" })
                    .keep_pointer_focus()
                    .tab_stop(false)
                    .width(m.space(4))
                    .height(m.space(4))
                    .min_width(0.)
                    .min_height(0.)
                    .padding(0.)
                    .shrink(0.)
                    .children(|cx| {
                        svg(
                            cx,
                            if *open {
                                &icons::CHEVRON_DOWN
                            } else if direction == Direction::Rtl {
                                &icons::CHEVRON_LEFT
                            } else {
                                &icons::CHEVRON_RIGHT
                            },
                        )
                        .size(m.space(4) as f32, m.space(4) as f32)
                        .color(if selected {
                            Color::OnAccent
                        } else {
                            Color::Muted
                        });
                        cx.pressed()
                    });
                if arrow.inner && (!cx.is_focused() || cx.focus_visible()) {
                    cx.request_pointer_focus();
                }
                if arrow.clicked() {
                    *open = !*open;
                    cx.request_rebuild();
                }
            } else {
                column(cx).width(m.space(4)).height(1.).shrink(0.).end();
            }
            text(cx, label)
                .font_size(m.font_size)
                .weight(400)
                .ellipsis(true)
                .min_width(0.);
        })
        .response;
    if open.as_deref().copied().unwrap_or(false) {
        content(cx);
    }
    response
}

/// A tree container with an application-directed layout and one keyboard tab stop.
pub fn tree_base<'u, 'e>(cx: &'u mut UiContext<'e>) -> crate::Layout<'u, 'e> {
    column(cx).semantic_role(WidgetRole::Tree)
}

/// The visual row's position and disclosure state in a composed tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeItemState {
    pub depth: usize,
    pub expanded: Option<bool>,
}

/// A tree row and its optional group, with application-owned disclosure state.
pub struct TreeItemBase<'u, 'e, 's> {
    cx: &'u mut UiContext<'e>,
    key: Key,
    label: Cow<'s, str>,
    open: Option<&'s mut bool>,
    selected: Option<bool>,
    disabled: bool,
}

pub fn tree_item_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'s, str>>,
    open: Option<&'s mut bool>,
) -> TreeItemBase<'u, 'e, 's> {
    let key = cx.engine.auto_key(cx.parent);
    TreeItemBase {
        cx,
        key,
        label: label.into(),
        open,
        selected: None,
        disabled: false,
    }
}

impl crate::ImplicitKey for TreeItemBase<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.key
    }

    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}

impl TreeItemBase<'_, '_, '_> {
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Supply the tree row face and, for an expanded branch, the child group.
    /// The row receives the retained level and post-input expansion state.
    pub fn children<R>(
        self,
        face: impl FnOnce(crate::ButtonBase<'_, '_, '_>, TreeItemState) -> crate::InnerResponse<R>,
        group: impl FnOnce(crate::Layout<'_, '_>),
    ) -> crate::InnerResponse<R> {
        let Self {
            cx,
            key,
            label,
            mut open,
            selected,
            disabled,
        } = self;
        let mut depth = 0;
        let mut direction = cx.inherited.layout.direction;
        for entity in std::iter::successors(Some(cx.parent), |&id| cx.engine.parent(id)) {
            let Some(node) = cx.engine.node(entity) else {
                break;
            };
            if node.style.role == Some(WidgetRole::Tree) {
                direction = node.style.layout.direction;
                break;
            }
            if node.style.layout.tree_child_group {
                depth += 1;
            }
        }

        column(cx)
            .key(key)
            .shrink(0.)
            .direction(direction)
            .tree_item_wrapper()
            .children(|cx| {
                let mut row = button_base(cx, label)
                    .key(Key::Static("__tree_row"))
                    .direction(direction)
                    .shrink(0.)
                    .semantic_role(WidgetRole::TreeItem)
                    .tree_depth(depth)
                    .disabled(disabled);
                if let Some(selected) = selected {
                    row = row.selected(selected);
                }
                if let Some(open) = open.as_deref_mut() {
                    row = row.tree_branch(open);
                }
                let result = face(
                    row,
                    TreeItemState {
                        depth,
                        expanded: open.as_deref().copied(),
                    },
                );
                if open.as_deref() == Some(&true) {
                    group(
                        column(cx)
                            .key(Key::Static("__tree_group"))
                            .tree_child_group()
                            .direction(direction)
                            .shrink(0.),
                    );
                }
                result
            })
            .inner
    }
}

/// Draw a pointer disclosure affordance inside a composed tree row.
/// Its activation changes the row's expanded binding without adding a tab stop.
pub fn tree_disclosure<'s, R>(
    cx: &mut UiContext<'_>,
    label: impl Into<Cow<'s, str>>,
    face: impl FnOnce(crate::ButtonBase<'_, '_, '_>) -> crate::InnerResponse<R>,
) -> crate::InnerResponse<R> {
    let has_branch = std::iter::successors(Some(cx.parent), |&id| cx.engine.parent(id))
        .find_map(|entity| {
            let node = cx.engine.node(entity)?;
            (node.kind == crate::Kind::ButtonBase)
                .then_some(node.style.layout.tree_managed_disclosure)
        })
        .unwrap_or(false);
    face(cx.tree_disclosure_button(label.into(), has_branch))
}
