//! Hierarchical tree rows and child groups, following MyGO ui/tree.go
//! at 74c3f26d8725e839a611e7ce0ef38388a906db20.

use std::{cell::RefCell, rc::Rc};

use plico::{Direction, icons, widgets::PrefixSearch};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent,
};

use crate::{
    AccessCx, Align, BoxConstraints, Color, DirtyFlags, EventCx, EventResult, Justify, Key,
    LayoutCx, NodeId, PaintCx, Response, Size, Ui, Widget, WidgetSpec,
    style::{BoxStyle, FlexDirection},
    widgets::{Button, ButtonWidget, button_base, column, icon, text},
};

#[derive(Clone)]
struct TreeScope {
    state: Rc<RefCell<TreeState>>,
}

#[derive(Clone)]
struct TreeRowInfo {
    id: NodeId,
    depth: usize,
    is_branch: bool,
    is_open: bool,
    label: Rc<str>,
}

#[derive(Default)]
struct TreeState {
    rows: Vec<TreeRowInfo>,
    pending_toggle: Option<NodeId>,
    last_focus: Option<NodeId>,
    search: PrefixSearch,
}

impl TreeState {
    fn navigate(
        &mut self,
        current_id: NodeId,
        key: &str,
        now: std::time::Duration,
    ) -> Option<(Option<NodeId>, Option<NodeId>)> {
        if self.rows.is_empty() {
            return None;
        }
        let current_idx = self.rows.iter().position(|r| r.id == current_id);
        match key {
            "ArrowDown" => {
                let next = current_idx.map_or(0, |i| (i + 1).min(self.rows.len() - 1));
                Some((Some(self.rows[next].id), None))
            }
            "ArrowUp" => {
                let prev = current_idx.map_or(0, |i| i.saturating_sub(1));
                Some((Some(self.rows[prev].id), None))
            }
            "Home" => Some((Some(self.rows[0].id), None)),
            "End" => Some((Some(self.rows[self.rows.len() - 1].id), None)),
            "ArrowRight" => {
                let idx = current_idx?;
                let row = &self.rows[idx];
                if row.is_branch {
                    if !row.is_open {
                        Some((None, Some(row.id)))
                    } else if let Some(next) = self.rows.get(idx + 1)
                        && next.depth > row.depth
                    {
                        Some((Some(next.id), None))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            "ArrowLeft" => {
                let idx = current_idx?;
                let row = &self.rows[idx];
                if row.is_branch && row.is_open {
                    Some((None, Some(row.id)))
                } else {
                    let parent = self.rows[..idx]
                        .iter()
                        .rev()
                        .find(|r| r.depth < row.depth)?;
                    Some((Some(parent.id), None))
                }
            }
            _ => {
                let found =
                    self.search
                        .find(key, now, current_idx, self.rows.len(), |i, prefix| {
                            self.rows[i].label.to_ascii_lowercase().starts_with(prefix)
                        })?;
                Some((Some(self.rows[found].id), None))
            }
        }
    }
}

pub(crate) struct TreeWidget {
    state: Rc<RefCell<TreeState>>,
    style: BoxStyle,
    label: Option<String>,
    taffy_layout: super::flex::TaffyLayout,
}

impl TreeWidget {
    pub(crate) fn tab_entry(&self, tree: &crate::tree::TreeInner) -> Option<NodeId> {
        let state = self.state.borrow();
        let visible = |id: NodeId| {
            tree.get_pod(id).is_some_and(|pod| {
                pod.world_scale != 0. && pod.widget.as_deref().is_some_and(Widget::focusable)
            }) && !tree.is_inert(id)
        };
        state
            .last_focus
            .filter(|&id| state.rows.iter().any(|row| row.id == id) && visible(id))
            .or_else(|| state.rows.iter().map(|row| row.id).find(|&id| visible(id)))
    }
}

impl Widget for TreeWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.style.to_taffy_flex(FlexDirection::Column);
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_children(scene);
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Tree;
        node.label = self.label.clone();
    }

    crate::impl_widget_any!();
}

struct TreeSpec {
    style: BoxStyle,
    label: Option<String>,
}

impl WidgetSpec for TreeSpec {
    type Widget = TreeWidget;
    type Response = Rc<RefCell<TreeState>>;

    fn mount(self) -> (Self::Widget, Self::Response) {
        let state = Rc::new(RefCell::new(TreeState::default()));
        (
            TreeWidget {
                state: Rc::clone(&state),
                style: self.style,
                label: self.label,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            state,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, Rc::clone(&widget.state))
    }
}

/// A hierarchical tree container with keyboard navigation and typeahead.

pub fn tree(ui: &mut Ui<'_>, content: impl FnOnce(&mut Ui<'_>)) {
    tree_impl(ui, None, content);
}

/// A hierarchical tree container with an explicit accessible label.

pub fn tree_with_label(ui: &mut Ui<'_>, label: &str, content: impl FnOnce(&mut Ui<'_>)) {
    tree_impl(ui, Some(label.to_owned()), content);
}

fn tree_impl(ui: &mut Ui<'_>, label: Option<String>, content: impl FnOnce(&mut Ui<'_>)) {
    let style = BoxStyle {
        width: crate::Length::Percent(100.),
        gap: 0.,
        ..BoxStyle::default()
    };
    let (owner, state) = ui.widget(TreeSpec { style, label });
    state.borrow_mut().rows.clear();
    ui.with_parent(owner, |ui| {
        ui.provide(
            TreeScope {
                state: Rc::clone(&state),
            },
            content,
        );
    });
    state.borrow_mut().pending_toggle = None;
}

pub(crate) struct TreeItemWidget {
    button: ButtonWidget,
    tree_state: Option<Rc<RefCell<TreeState>>>,
    selected: bool,
    expanded: Option<bool>,
}

impl TreeItemWidget {
    pub(crate) fn remember_focus(&self, id: NodeId) {
        if let Some(state) = &self.tree_state {
            state.borrow_mut().last_focus = Some(id);
        }
    }
}

impl Widget for TreeItemWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.button.taffy_style()
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.button.layout(cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        self.button.paint(cx, scene);
    }

    fn focusable(&self) -> bool {
        self.button.focusable()
    }

    fn interactive(&self) -> bool {
        self.button.interactive()
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if let UiEvent::Key(key) = event
            && key.phase == KeyPhase::Down
            && !matches!(key.key.as_str(), "Enter" | " ")
            && let Some(tree_state) = &self.tree_state
        {
            let command = match (self.button.style.direction, key.key.as_str()) {
                (Direction::Rtl, "ArrowLeft") => "ArrowRight",
                (Direction::Rtl, "ArrowRight") => "ArrowLeft",
                (_, key) => key,
            };
            let outcome = tree_state
                .borrow_mut()
                .navigate(cx.node_id(), command, cx.now());
            if let Some((focus_target, toggle_target)) = outcome {
                let mut result = EventResult::HANDLED;
                if let Some(id) = focus_target {
                    cx.focus_node(id);
                    result.request_rebuild = true;
                }
                if let Some(id) = toggle_target {
                    tree_state.borrow_mut().pending_toggle = Some(id);
                    result.request_rebuild = true;
                }
                return result;
            }
            return EventResult::IGNORED;
        }
        let result = self.button.on_event(cx, event);
        if matches!(
            event,
            UiEvent::Pointer(p) if p.phase == PointerPhase::Down && p.button == Some(PointerButton::Primary)
        ) {
            cx.focus_self();
        }
        result
    }

    fn accessibility(&self, cx: &AccessCx<'_>, node: &mut SemanticNode) {
        self.button.accessibility(cx, node);
        node.role = SemanticRole::TreeItem;
        node.states.selected = Some(self.selected);
        node.states.expanded = self.expanded;
    }

    crate::impl_widget_any!();
}

struct TreeItemSpec<'a> {
    button: Button<'a>,
    tree_state: Option<Rc<RefCell<TreeState>>>,
    selected: bool,
    expanded: Option<bool>,
}

impl WidgetSpec for TreeItemSpec<'_> {
    type Widget = TreeItemWidget;
    type Response = Response;

    fn explicit_key(&self) -> Option<Key> {
        self.button.explicit_key()
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let (button, response) = self.button.mount();
        (
            TreeItemWidget {
                button,
                tree_state: self.tree_state,
                selected: self.selected,
                expanded: self.expanded,
            },
            response,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let (mut dirty, response) = self.button.update(&mut widget.button);
        widget.tree_state = self.tree_state;
        if widget.selected != self.selected || widget.expanded != self.expanded {
            widget.selected = self.selected;
            widget.expanded = self.expanded;
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, response)
    }
}

struct DisclosureWidget {
    label: String,
    row_id: NodeId,
    size: f32,
    pressed: bool,
    toggled: bool,
    taffy_layout: super::flex::TaffyLayout,
}

impl Widget for DisclosureWidget {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle {
            width: crate::Length::Px(self.size),
            height: crate::Length::Px(self.size),
            shrink: 0.,
            align: Some(Align::Center),
            justify: Some(Justify::Center),
            ..BoxStyle::default()
        }
        .to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.taffy_style();
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    fn focusable(&self) -> bool {
        false
    }

    fn interactive(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(pointer) = event else {
            return EventResult::IGNORED;
        };
        match pointer.phase {
            PointerPhase::Down if pointer.button == Some(PointerButton::Primary) => {
                self.pressed = true;
                cx.focus_node(self.row_id);
                let mut r = EventResult::HANDLED;
                r.request_rebuild = true;
                r
            }
            PointerPhase::Up if self.pressed && pointer.button == Some(PointerButton::Primary) => {
                self.pressed = false;
                cx.focus_node(self.row_id);
                let mut r = EventResult::HANDLED;
                if cx.rect().contains((pointer.position.x, pointer.position.y)) {
                    self.toggled = true;
                    r.request_rebuild = true;
                }
                r
            }
            PointerPhase::Cancel => {
                self.pressed = false;
                EventResult::IGNORED
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Button;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}

struct DisclosureSpec {
    label: &'static str,
    row_id: NodeId,
    size: f32,
}

impl WidgetSpec for DisclosureSpec {
    type Widget = DisclosureWidget;
    type Response = bool;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            DisclosureWidget {
                label: self.label.to_owned(),
                row_id: self.row_id,
                size: self.size,
                pressed: false,
                toggled: false,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            false,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.label != self.label {
            self.label.clone_into(&mut widget.label);
            dirty |= DirtyFlags::ACCESS;
        }
        widget.row_id = self.row_id;
        if (widget.size - self.size).abs() > f32::EPSILON {
            widget.size = self.size;
            dirty |= DirtyFlags::LAYOUT;
        }
        let toggled = std::mem::take(&mut widget.toggled);
        (dirty, toggled)
    }
}

/// One row of a [`tree`]: a pointer disclosure arrow for branches, then a
/// selectable label. Indentation belongs to the row so clicking it selects
/// and focuses the item.

pub fn tree_item(
    ui: &mut Ui<'_>,
    label: &str,
    selected: bool,
    mut open: Option<&mut bool>,
    depth: usize,
    content: impl FnOnce(&mut Ui<'_>),
) -> Response {
    let m = ui.theme().metrics;
    let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
    let tree_state = ui.env::<TreeScope>().map(|s| Rc::clone(&s.state));
    let inset = f32::from(m.space(1)) + depth as f32 * f32::from(m.space(4));
    let end = f32::from(m.space(2));
    let icon_size = f32::from(m.space(4));

    let (left_pad, right_pad) = if direction == Direction::Rtl {
        (end, inset)
    } else {
        (inset, end)
    };
    let mut btn = button_base(label)
        .direction(direction)
        .width_full()
        .height(f32::from(m.space(7)))
        .min_width(0.)
        .padding_top(0.)
        .padding_bottom(0.)
        .padding_left(left_pad)
        .padding_right(right_pad)
        .justify(Justify::Start)
        .align(Align::Center)
        .gap(f32::from(m.spacing) * 0.5)
        .radius(f32::from(m.radius))
        .selected(selected)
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
        btn = btn.background(Color::Accent);
    }

    let is_branch = open.is_some();
    let is_open_initial = open.as_deref().copied();

    let mut toggled_by_arrow = false;
    let (row_id, response) = ui.widget(TreeItemSpec {
        button: btn,
        tree_state: tree_state.clone(),
        selected,
        expanded: is_open_initial,
    });

    let mut toggled_by_key = false;
    if let Some(state) = &tree_state {
        let mut s = state.borrow_mut();
        if s.pending_toggle == Some(row_id) {
            s.pending_toggle = None;
            toggled_by_key = true;
        }
    }

    ui.with_parent(row_id, |ui| {
        if let Some(is_open) = is_open_initial {
            let arrow_label = if is_open { "Collapse" } else { "Expand" };
            let (_, toggled, ()) = ui.container(
                DisclosureSpec {
                    label: arrow_label,
                    row_id,
                    size: icon_size,
                },
                |ui| {
                    let glyph = if is_open {
                        &icons::CHEVRON_DOWN
                    } else if direction == Direction::Rtl {
                        &icons::CHEVRON_LEFT
                    } else {
                        &icons::CHEVRON_RIGHT
                    };
                    icon(glyph)
                        .size(icon_size, icon_size)
                        .color(if selected {
                            Color::OnAccent
                        } else {
                            Color::Muted
                        })
                        .show(ui);
                },
            );
            toggled_by_arrow = toggled;
        } else {
            column()
                .width(icon_size)
                .height(1.)
                .shrink(0.)
                .show(ui, |_| {});
        }
        text(label)
            .font_size(f32::from(m.font_size))
            .weight(400)
            .color(if selected {
                Color::OnAccent
            } else {
                Color::Foreground
            })
            .ellipsis(true)
            .semantic_hidden()
            .show(ui);
    });

    if (toggled_by_arrow || toggled_by_key)
        && let Some(flag) = open.as_deref_mut()
    {
        *flag = !*flag;
        ui.request_rebuild();
    }

    let is_open_now = open.as_deref().copied().unwrap_or(false);
    if let Some(state) = &tree_state {
        state.borrow_mut().rows.push(TreeRowInfo {
            id: row_id,
            depth,
            is_branch,
            is_open: is_open_now,
            label: Rc::from(label),
        });
    }

    if is_open_now {
        content(ui);
    }

    response
}
