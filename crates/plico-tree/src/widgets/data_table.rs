//! Virtualized data table, outline, and outline table with MyGO multi-select,
//! measured-height paging, and keyboard navigation.

use std::{cell::RefCell, collections::HashSet, hash::Hash, rc::Rc};

use plico::{
    Key as PlicoKey, icons,
    widgets::{
        OutlineState, OutlineTableState, PrefixSearch, RowSpan, TableColumnSpec, TableState,
        choose_key,
    },
};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent,
};

use crate::{
    AccessCx, Align, BoxConstraints, Color, DirtyFlags, EventCx, EventResult, Justify, Key,
    LayoutCx, Length, NodeId, PaintCx, Size, Ui, Widget, WidgetSpec,
    style::{BoxStyle, FlexDirection},
    widgets::{column, icon, row, scroll, text},
};

#[derive(Clone, Copy)]
enum CollectionAction {
    Click {
        index: usize,
        shift: bool,
        primary: bool,
    },
    ToggleDisclosure(usize),
    Key {
        kind: CollectionKey,
        shift: bool,
        ctrl: bool,
    },
    TypeChar {
        ch: char,
        now: std::time::Duration,
    },
}

#[derive(Clone, Copy)]
enum CollectionKey {
    Down,
    Up,
    Home,
    End,
    PageDown,
    PageUp,
    Space,
    Right,
    Left,
}

#[derive(Default)]
struct CollectionController {
    actions: Vec<CollectionAction>,
    row_heights: Vec<f32>,
    body_height: f32,
    scroll_offset: f32,
    pivot: Option<usize>,
    cursor: Option<usize>,
    span: RowSpan,
    search: PrefixSearch,
}

impl CollectionController {
    fn row_height(&self, index: usize, default_h: f32) -> f32 {
        self.row_heights
            .get(index)
            .copied()
            .filter(|&h| h > 0.)
            .unwrap_or(default_h)
    }

    fn row_top(&self, index: usize, default_h: f32) -> f32 {
        (0..index).map(|i| self.row_height(i, default_h)).sum()
    }

    fn page_target(
        &self,
        from: usize,
        down: bool,
        count: usize,
        default_h: f32,
        is_selectable: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let page = self.body_height.max(default_h);
        if down {
            let start_top = self.row_top(from, default_h);
            let target_y = start_top + page;
            let mut y = 0.;
            let mut landed = count - 1;
            for i in 0..count {
                let h = self.row_height(i, default_h);
                if y + h > target_y {
                    landed = i;
                    break;
                }
                y += h;
            }
            if landed <= from {
                landed = (from + 1).min(count - 1);
            }
            // Snap to nearest selectable row (preferring forward, then backward).
            (landed..count)
                .find(|&i| is_selectable(i))
                .or_else(|| (from..=landed).rev().find(|&i| is_selectable(i)))
        } else {
            let start_bottom = self.row_top(from, default_h) + self.row_height(from, default_h);
            let target_y = (start_bottom - page).max(0.);
            let mut y = 0.;
            let mut landed = 0;
            for i in 0..count {
                let h = self.row_height(i, default_h);
                if y + h > target_y {
                    landed = i;
                    break;
                }
                y += h;
            }
            if landed >= from && from > 0 {
                landed = from - 1;
            }
            (0..=landed)
                .rev()
                .find(|&i| is_selectable(i))
                .or_else(|| (landed..=from).find(|&i| is_selectable(i)))
        }
    }
}

struct CollectionWidget {
    role: SemanticRole,
    label: String,
    controller: Rc<RefCell<CollectionController>>,
    style: BoxStyle,
    taffy_layout: super::flex::TaffyLayout,
}

impl Widget for CollectionWidget {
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

    fn focusable(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Key(ev) = event else {
            return EventResult::IGNORED;
        };
        if ev.phase != KeyPhase::Down {
            return EventResult::IGNORED;
        }
        let kind = match ev.key.as_str() {
            "ArrowDown" => Some(CollectionKey::Down),
            "ArrowUp" => Some(CollectionKey::Up),
            "Home" => Some(CollectionKey::Home),
            "End" => Some(CollectionKey::End),
            "PageDown" => Some(CollectionKey::PageDown),
            "PageUp" => Some(CollectionKey::PageUp),
            " " | "Space" => Some(CollectionKey::Space),
            "ArrowRight" => Some(CollectionKey::Right),
            "ArrowLeft" => Some(CollectionKey::Left),
            _ => None,
        };
        if let Some(kind) = kind {
            self.controller
                .borrow_mut()
                .actions
                .push(CollectionAction::Key {
                    kind,
                    shift: ev.modifiers.shift(),
                    ctrl: ev.modifiers.control(),
                });
            return EventResult::REBUILD;
        }
        let mut chars = ev.key.chars();
        if let (Some(ch), None) = (chars.next(), chars.next())
            && !ch.is_control()
        {
            self.controller
                .borrow_mut()
                .actions
                .push(CollectionAction::TypeChar { ch, now: cx.now() });
            return EventResult::REBUILD;
        }
        EventResult::IGNORED
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = self.role;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}

struct CollectionSpec {
    role: SemanticRole,
    label: String,
    style: BoxStyle,
}

impl WidgetSpec for CollectionSpec {
    type Widget = CollectionWidget;
    type Response = Rc<RefCell<CollectionController>>;

    fn mount(self) -> (Self::Widget, Self::Response) {
        let controller = Rc::new(RefCell::new(CollectionController::default()));
        (
            CollectionWidget {
                role: self.role,
                label: self.label,
                controller: Rc::clone(&controller),
                style: self.style,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            controller,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.role != self.role || widget.label != self.label {
            widget.role = self.role;
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, Rc::clone(&widget.controller))
    }
}

struct CollectionRowWidget {
    owner: NodeId,
    index: usize,
    selectable: bool,
    role: SemanticRole,
    label: String,
    selected: bool,
    expanded: Option<bool>,
    controller: Rc<RefCell<CollectionController>>,
    style: BoxStyle,
    taffy_layout: super::flex::TaffyLayout,
}

impl Widget for CollectionRowWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.style.to_taffy_flex(FlexDirection::Row);
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_children(scene);
    }

    fn interactive(&self) -> bool {
        self.selectable
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if !self.selectable {
            return EventResult::IGNORED;
        }
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        if ev.phase == PointerPhase::Down && ev.button == Some(PointerButton::Primary) {
            cx.focus_node(self.owner);
            let primary = if cfg!(target_os = "macos") {
                ev.modifiers.meta()
            } else {
                ev.modifiers.control()
            };
            self.controller
                .borrow_mut()
                .actions
                .push(CollectionAction::Click {
                    index: self.index,
                    shift: ev.modifiers.shift(),
                    primary,
                });
            return EventResult::REBUILD;
        }
        EventResult::IGNORED
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = self.role;
        node.label = Some(self.label.clone());
        if self.selectable {
            node.states.selected = Some(self.selected);
        }
        node.states.expanded = self.expanded;
    }

    crate::impl_widget_any!();
}

struct CollectionRowSpec {
    key: Key,
    owner: NodeId,
    index: usize,
    selectable: bool,
    role: SemanticRole,
    label: String,
    selected: bool,
    expanded: Option<bool>,
    controller: Rc<RefCell<CollectionController>>,
    style: BoxStyle,
}

impl WidgetSpec for CollectionRowSpec {
    type Widget = CollectionRowWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        Some(self.key)
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            CollectionRowWidget {
                owner: self.owner,
                index: self.index,
                selectable: self.selectable,
                role: self.role,
                label: self.label,
                selected: self.selected,
                expanded: self.expanded,
                controller: self.controller,
                style: self.style,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        widget.owner = self.owner;
        widget.index = self.index;
        widget.selectable = self.selectable;
        widget.controller = self.controller;
        if widget.role != self.role
            || widget.label != self.label
            || widget.selected != self.selected
            || widget.expanded != self.expanded
        {
            widget.role = self.role;
            widget.label = self.label;
            widget.selected = self.selected;
            widget.expanded = self.expanded;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

struct RowDisclosureWidget {
    owner: NodeId,
    index: usize,
    label: String,
    size: f32,
    pressed: bool,
    controller: Rc<RefCell<CollectionController>>,
    taffy_layout: super::flex::TaffyLayout,
}

impl Widget for RowDisclosureWidget {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle {
            width: Length::Px(self.size),
            height: Length::Px(self.size),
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

    fn interactive(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        match ev.phase {
            PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                self.pressed = true;
                cx.focus_node(self.owner);
                EventResult::HANDLED
            }
            PointerPhase::Up if self.pressed && ev.button == Some(PointerButton::Primary) => {
                self.pressed = false;
                if cx.rect().contains((ev.position.x, ev.position.y)) {
                    self.controller
                        .borrow_mut()
                        .actions
                        .push(CollectionAction::ToggleDisclosure(self.index));
                    return EventResult::REBUILD;
                }
                EventResult::HANDLED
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

struct RowDisclosureSpec {
    owner: NodeId,
    index: usize,
    label: &'static str,
    size: f32,
    controller: Rc<RefCell<CollectionController>>,
}

impl WidgetSpec for RowDisclosureSpec {
    type Widget = RowDisclosureWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            RowDisclosureWidget {
                owner: self.owner,
                index: self.index,
                label: self.label.to_owned(),
                size: self.size,
                pressed: false,
                controller: self.controller,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        widget.owner = self.owner;
        widget.index = self.index;
        widget.controller = self.controller;
        if widget.label != self.label {
            self.label.clone_into(&mut widget.label);
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, ())
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared collection behavior takes each row operation explicitly"
)]
fn process_collection_actions<K: Clone + Eq + Hash>(
    ctrl: &mut CollectionController,
    count: usize,
    default_row_h: f32,
    selected: &mut Option<K>,
    selection: &mut Option<HashSet<K>>,
    is_selectable: impl Fn(usize) -> bool,
    key_at: impl Fn(usize) -> Option<K>,
    label_at: impl Fn(usize) -> String,
    mut on_disclosure: impl FnMut(usize, Option<bool>),
) -> bool {
    let actions = std::mem::take(&mut ctrl.actions);
    if actions.is_empty() || count == 0 {
        return false;
    }
    let mac = cfg!(target_os = "macos");
    let mut changed = false;

    for action in actions {
        match action {
            CollectionAction::ToggleDisclosure(index) => {
                on_disclosure(index, None);
                changed = true;
            }
            CollectionAction::Click {
                index,
                shift,
                primary,
            } => {
                if !is_selectable(index) {
                    continue;
                }
                let Some(key) = key_at(index) else {
                    continue;
                };
                if let Some(chosen) = selection.as_mut() {
                    if shift {
                        let pivot = ctrl.pivot.or(ctrl.cursor).unwrap_or(index);
                        ctrl.pivot = Some(pivot);
                        ctrl.span.extend(
                            chosen,
                            pivot,
                            index,
                            |i| is_selectable(i).then(|| key_at(i)).flatten(),
                            primary,
                            mac,
                        );
                        ctrl.cursor = Some(index);
                    } else if primary {
                        choose_key(chosen, &key, true);
                        ctrl.cursor = Some(index);
                        ctrl.pivot = Some(index);
                        ctrl.span = RowSpan::between(index, index);
                    } else {
                        choose_key(chosen, &key, false);
                        ctrl.cursor = Some(index);
                        ctrl.pivot = Some(index);
                        ctrl.span = RowSpan::between(index, index);
                    }
                } else {
                    ctrl.cursor = Some(index);
                    ctrl.pivot = Some(index);
                }
                *selected = Some(key);
                changed = true;
            }
            CollectionAction::Key {
                kind,
                shift,
                ctrl: ctrl_key,
                ..
            } => match kind {
                CollectionKey::Space => {
                    if ctrl_key
                        && !mac
                        && let Some(idx) = ctrl.cursor
                        && is_selectable(idx)
                        && let Some(key) = key_at(idx)
                        && let Some(chosen) = selection.as_mut()
                    {
                        choose_key(chosen, &key, true);
                        ctrl.pivot = Some(idx);
                        ctrl.span = RowSpan::between(idx, idx);
                        *selected = Some(key);
                        changed = true;
                    }
                }
                CollectionKey::Right => {
                    if let Some(idx) = ctrl.cursor {
                        on_disclosure(idx, Some(true));
                        changed = true;
                    }
                }
                CollectionKey::Left => {
                    if let Some(idx) = ctrl.cursor {
                        on_disclosure(idx, Some(false));
                        changed = true;
                    }
                }
                CollectionKey::PageDown | CollectionKey::PageUp if mac && !shift => {
                    let delta = if matches!(kind, CollectionKey::PageDown) {
                        ctrl.body_height.max(default_row_h)
                    } else {
                        -ctrl.body_height.max(default_row_h)
                    };
                    ctrl.scroll_offset = (ctrl.scroll_offset + delta).max(0.);
                    changed = true;
                }
                CollectionKey::Down
                | CollectionKey::Up
                | CollectionKey::Home
                | CollectionKey::End
                | CollectionKey::PageDown
                | CollectionKey::PageUp => {
                    let current = ctrl.cursor.unwrap_or(0);
                    let target = match kind {
                        CollectionKey::Down => ((current + 1)..count).find(|&i| is_selectable(i)),
                        CollectionKey::Up => (0..current).rev().find(|&i| is_selectable(i)),
                        CollectionKey::Home => (0..count).find(|&i| is_selectable(i)),
                        CollectionKey::End => (0..count).rev().find(|&i| is_selectable(i)),
                        CollectionKey::PageDown => {
                            ctrl.page_target(current, true, count, default_row_h, &is_selectable)
                        }
                        CollectionKey::PageUp => {
                            ctrl.page_target(current, false, count, default_row_h, &is_selectable)
                        }
                        _ => None,
                    };
                    let Some(next) = target else {
                        continue;
                    };
                    ctrl.cursor = Some(next);
                    if ctrl_key && !shift && !mac {
                        changed = true;
                        continue;
                    }
                    let Some(key) = key_at(next) else {
                        continue;
                    };
                    if let Some(chosen) = selection.as_mut() {
                        if shift {
                            let pivot = ctrl.pivot.unwrap_or(current);
                            ctrl.pivot = Some(pivot);
                            ctrl.span.extend(
                                chosen,
                                pivot,
                                next,
                                |i| is_selectable(i).then(|| key_at(i)).flatten(),
                                false,
                                mac,
                            );
                        } else {
                            choose_key(chosen, &key, false);
                            ctrl.pivot = Some(next);
                            ctrl.span = RowSpan::between(next, next);
                        }
                    } else {
                        ctrl.pivot = Some(next);
                    }
                    *selected = Some(key);
                    changed = true;
                }
            },
            CollectionAction::TypeChar { ch, now } => {
                let mut buf = [0u8; 4];
                let typed = ch.encode_utf8(&mut buf);
                if let Some(found) =
                    ctrl.search
                        .find(typed, now, ctrl.cursor, count, |i, prefix| {
                            is_selectable(i) && label_at(i).to_ascii_lowercase().starts_with(prefix)
                        })
                {
                    ctrl.cursor = Some(found);
                    ctrl.pivot = Some(found);
                    ctrl.span = RowSpan::between(found, found);
                    if let Some(key) = key_at(found) {
                        if let Some(chosen) = selection.as_mut() {
                            choose_key(chosen, &key, false);
                        }
                        *selected = Some(key);
                    }
                    changed = true;
                }
            }
        }
    }
    changed
}

/// Owned virtualized data table builder backed by [`TableState`].
#[must_use = "call .rows(...) to render"]
pub struct DataTable {
    height: f32,
    cell_select: bool,
    aria_label: String,
    section_header: Option<Box<dyn Fn(usize) -> bool>>,
}

pub fn data_table() -> DataTable {
    DataTable {
        height: 240.,
        cell_select: false,
        aria_label: "Table".into(),
        section_header: None,
    }
}

impl DataTable {
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(32.);
        self
    }

    pub fn cell_select(mut self, enabled: bool) -> Self {
        self.cell_select = enabled;
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = label.into();
        self
    }

    pub fn section_headers(mut self, predicate: impl Fn(usize) -> bool + 'static) -> Self {
        self.section_header = Some(Box::new(predicate));
        self
    }

    #[track_caller]
    #[expect(
        clippy::too_many_arguments,
        reason = "Collection rendering keeps its data callbacks explicit"
    )]
    pub fn rows(
        self,
        ui: &mut Ui<'_>,
        state: &mut TableState,
        columns: &[TableColumnSpec<'_>],
        count: usize,
        key_fn: impl Fn(usize) -> PlicoKey,
        label_fn: impl Fn(usize) -> String,
        mut cell_fn: impl FnMut(&mut Ui<'_>, usize, usize),
    ) {
        let header_h = 28.;
        let body_h = (self.height - header_h).max(32.);
        let default_row_h = 30.;
        let style = BoxStyle {
            width: Length::Percent(100.),
            height: Length::Px(self.height),
            radius: 8.,
            border_width: 1.,
            border_color: Some(Color::Border),
            background: Some(Color::Panel),
            clip: true,
            ..BoxStyle::default()
        };
        let (owner, controller) = ui.widget(CollectionSpec {
            role: SemanticRole::Table,
            label: self.aria_label,
            style,
        });

        let is_header = |i: usize| self.section_header.as_ref().is_some_and(|f| f(i));
        let is_selectable = |i: usize| !is_header(i);

        {
            let mut ctrl = controller.borrow_mut();
            ctrl.body_height = body_h;
            if ctrl.row_heights.len() < count {
                ctrl.row_heights.resize(count, 0.);
            }
            if process_collection_actions(
                &mut ctrl,
                count,
                default_row_h,
                &mut state.selected,
                &mut state.selection,
                is_selectable,
                |i| Some(key_fn(i)),
                &label_fn,
                |_, _| {},
            ) {
                ui.request_rebuild();
            }
        }

        let mut measured: Vec<(usize, NodeId)> = Vec::new();
        ui.with_parent(owner, |ui| {
            // Header row
            row()
                .width_full()
                .height(header_h)
                .padding_x(8.)
                .gap(8.)
                .align(Align::Center)
                .background(Color::Control)
                .show(ui, |ui| {
                    for (ci, col) in columns.iter().enumerate() {
                        let mut cell = row().key(ci).align(Align::Center);
                        if col.width > 0. {
                            cell = cell.width(col.width);
                        } else {
                            cell = cell.grow(1.);
                        }
                        cell.show(ui, |ui| {
                            text(col.title)
                                .font_size(12.)
                                .weight(600)
                                .color(Color::Muted)
                                .show(ui);
                        });
                    }
                });

            let reveal_row = controller.borrow().cursor;
            scroll().width_full().height(body_h).show(ui, |ui| {
                // Render up to a reasonable window (all rows when count <= 40, or virtualized window)
                let render_limit = count.min(40);
                let mut start = 0usize;
                let mut end = render_limit;
                if count > 40 {
                    let c = reveal_row.unwrap_or(0);
                    start = c.saturating_sub(10);
                    end = (start + 30).min(count);
                }
                for i in start..end {
                    let key = key_fn(i);
                    let header = is_header(i);
                    let is_selected = !header
                        && state
                            .selection
                            .as_ref()
                            .map_or(state.selected == Some(key), |set| set.contains(&key));
                    let row_style = BoxStyle {
                        width: Length::Percent(100.),
                        padding: crate::Edges {
                            top: 4.,
                            right: 8.,
                            bottom: 4.,
                            left: 8.,
                        },
                        gap: 8.,
                        align: Some(Align::Center),
                        background: Some(if header {
                            Color::Surface
                        } else if is_selected {
                            Color::Selection
                        } else {
                            Color::Panel
                        }),
                        ..BoxStyle::default()
                    };
                    let (row_id, (), ()) = ui.container(
                        CollectionRowSpec {
                            key: Key::of(key),
                            owner,
                            index: i,
                            selectable: !header,
                            role: SemanticRole::Row,
                            label: label_fn(i),
                            selected: is_selected,
                            expanded: None,
                            controller: Rc::clone(&controller),
                            style: row_style,
                        },
                        |ui| {
                            for (ci, col) in columns.iter().enumerate() {
                                let mut cell = row().key(ci).align(Align::Center);
                                if col.width > 0. {
                                    cell = cell.width(col.width);
                                } else {
                                    cell = cell.grow(1.);
                                }
                                cell.show(ui, |ui| {
                                    cell_fn(ui, i, ci);
                                });
                            }
                        },
                    );
                    measured.push((i, row_id));
                }
            });
        });

        let mut ctrl = controller.borrow_mut();
        for (i, id) in measured {
            if let Some(rect) = ui.rect_of(id)
                && i < ctrl.row_heights.len()
            {
                ctrl.row_heights[i] = rect.height() as f32;
            }
        }
    }
}

/// Owned virtualized outline builder backed by [`OutlineState`].
#[must_use = "call .rows(...) to render"]
pub struct Outline {
    height: f32,
    aria_label: String,
    generation: Option<u64>,
}

pub fn outline() -> Outline {
    Outline {
        height: 200.,
        aria_label: "Outline".into(),
        generation: None,
    }
}

impl Outline {
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(32.);
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = label.into();
        self
    }

    pub fn generation(mut self, generation: u64) -> Self {
        self.generation = Some(generation);
        self
    }

    #[track_caller]
    #[expect(
        clippy::too_many_arguments,
        reason = "Collection rendering keeps its data callbacks explicit"
    )]
    pub fn rows<'a, K: Clone + Eq + Hash + 'a>(
        self,
        ui: &mut Ui<'_>,
        state: &mut OutlineState<K>,
        roots: &'a [K],
        children: impl Fn(&K) -> Option<&'a [K]>,
        key_fn: impl Fn(&K) -> PlicoKey,
        label_fn: impl Fn(&K) -> &'a str,
        mut row_fn: impl FnMut(&mut Ui<'_>, &K),
    ) {
        state.sync_hierarchy(roots, &children, self.generation);
        let count = state.row_count();
        let default_row_h = 28.;
        let style = BoxStyle {
            width: Length::Percent(100.),
            height: Length::Px(self.height),
            radius: 8.,
            border_width: 1.,
            border_color: Some(Color::Border),
            background: Some(Color::Panel),
            clip: true,
            ..BoxStyle::default()
        };
        let (owner, controller) = ui.widget(CollectionSpec {
            role: SemanticRole::Tree,
            label: self.aria_label,
            style,
        });

        let mut disclosure_change: Option<(K, Option<bool>)> = None;
        {
            let mut ctrl = controller.borrow_mut();
            ctrl.body_height = self.height;
            if ctrl.row_heights.len() < count {
                ctrl.row_heights.resize(count, 0.);
            }
            let items: Vec<K> = (0..count).filter_map(|i| state.item(i).cloned()).collect();
            if process_collection_actions(
                &mut ctrl,
                count,
                default_row_h,
                &mut state.selected,
                &mut state.selection,
                |_| true,
                |i| items.get(i).cloned(),
                |i| {
                    items
                        .get(i)
                        .map_or_else(String::new, |k| label_fn(k).to_owned())
                },
                |idx, force| {
                    if let Some(k) = items.get(idx).cloned() {
                        disclosure_change = Some((k, force));
                    }
                },
            ) {
                ui.request_rebuild();
            }
        }
        if let Some((k, force)) = disclosure_change {
            let next = force.unwrap_or(!state.is_expanded(&k));
            if state.set_expanded(k, next) {
                state.sync_hierarchy(roots, &children, self.generation);
                ui.request_rebuild();
            }
        }

        let count = state.row_count();
        let mut measured = Vec::new();
        ui.with_parent(owner, |ui| {
            scroll().width_full().height(self.height).show(ui, |ui| {
                for i in 0..count {
                    let Some(item) = state.item(i).cloned() else {
                        continue;
                    };
                    let depth = state.depth(i).unwrap_or(0);
                    let branch = state.is_branch(i);
                    let is_open = branch.then(|| state.is_expanded(&item));
                    let is_selected = state
                        .selection
                        .as_ref()
                        .map_or(state.selected.as_ref() == Some(&item), |set| {
                            set.contains(&item)
                        });
                    let indent = 6. + depth as f32 * 16.;
                    let row_style = BoxStyle {
                        width: Length::Percent(100.),
                        height: Length::Px(default_row_h),
                        padding: crate::Edges {
                            top: 0.,
                            right: 8.,
                            bottom: 0.,
                            left: indent,
                        },
                        gap: 4.,
                        align: Some(Align::Center),
                        background: Some(if is_selected {
                            Color::Selection
                        } else {
                            Color::Panel
                        }),
                        ..BoxStyle::default()
                    };
                    let (row_id, (), ()) = ui.container(
                        CollectionRowSpec {
                            key: Key::of(key_fn(&item)),
                            owner,
                            index: i,
                            selectable: true,
                            role: SemanticRole::TreeItem,
                            label: label_fn(&item).to_owned(),
                            selected: is_selected,
                            expanded: is_open,
                            controller: Rc::clone(&controller),
                            style: row_style,
                        },
                        |ui| {
                            if let Some(open) = is_open {
                                let _ = ui.container(
                                    RowDisclosureSpec {
                                        owner,
                                        index: i,
                                        label: if open { "Collapse" } else { "Expand" },
                                        size: 16.,
                                        controller: Rc::clone(&controller),
                                    },
                                    |ui| {
                                        icon(if open {
                                            &icons::CHEVRON_DOWN
                                        } else {
                                            &icons::CHEVRON_RIGHT
                                        })
                                        .size(14., 14.)
                                        .color(Color::Muted)
                                        .show(ui);
                                    },
                                );
                            } else {
                                column().width(16.).height(1.).shrink(0.).show(ui, |_| {});
                            }
                            row_fn(ui, &item);
                        },
                    );
                    measured.push((i, row_id));
                }
            });
        });

        let mut ctrl = controller.borrow_mut();
        for (i, id) in measured {
            if let Some(rect) = ui.rect_of(id)
                && i < ctrl.row_heights.len()
            {
                ctrl.row_heights[i] = rect.height() as f32;
            }
        }
    }
}

/// Owned virtualized multi-column outline table builder backed by [`OutlineTableState`].
#[must_use = "call .rows(...) to render"]
pub struct OutlineTable {
    height: f32,
    aria_label: String,
    generation: Option<u64>,
}

pub fn outline_table() -> OutlineTable {
    OutlineTable {
        height: 200.,
        aria_label: "Outline table".into(),
        generation: None,
    }
}

impl OutlineTable {
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(32.);
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = label.into();
        self
    }

    pub fn generation(mut self, generation: u64) -> Self {
        self.generation = Some(generation);
        self
    }

    #[track_caller]
    #[expect(
        clippy::too_many_arguments,
        reason = "Collection rendering keeps its data callbacks explicit"
    )]
    pub fn rows<'a, K: Clone + Eq + Hash + 'a>(
        self,
        ui: &mut Ui<'_>,
        state: &mut OutlineTableState<K>,
        columns: &[TableColumnSpec<'_>],
        roots: &'a [K],
        children: impl Fn(&K) -> Option<&'a [K]>,
        key_fn: impl Fn(&K) -> PlicoKey,
        label_fn: impl Fn(&K) -> &'a str,
        mut cell_fn: impl FnMut(&mut Ui<'_>, &K, usize),
    ) {
        state
            .tree_mut()
            .sync_hierarchy(roots, &children, self.generation);
        let header_h = 28.;
        let body_h = (self.height - header_h).max(32.);
        let default_row_h = 28.;
        let count = state.row_count();
        let style = BoxStyle {
            width: Length::Percent(100.),
            height: Length::Px(self.height),
            radius: 8.,
            border_width: 1.,
            border_color: Some(Color::Border),
            background: Some(Color::Panel),
            clip: true,
            ..BoxStyle::default()
        };
        let (owner, controller) = ui.widget(CollectionSpec {
            role: SemanticRole::Tree,
            label: self.aria_label,
            style,
        });

        let mut disclosure_change: Option<(K, Option<bool>)> = None;
        {
            let mut ctrl = controller.borrow_mut();
            ctrl.body_height = body_h;
            if ctrl.row_heights.len() < count {
                ctrl.row_heights.resize(count, 0.);
            }
            let items: Vec<K> = (0..count).filter_map(|i| state.item(i).cloned()).collect();
            if process_collection_actions(
                &mut ctrl,
                count,
                default_row_h,
                &mut state.table.selected,
                &mut state.table.selection,
                |_| true,
                |i| items.get(i).map(&key_fn),
                |i| {
                    items
                        .get(i)
                        .map_or_else(String::new, |k| label_fn(k).to_owned())
                },
                |idx, force| {
                    if let Some(k) = items.get(idx).cloned() {
                        disclosure_change = Some((k, force));
                    }
                },
            ) {
                ui.request_rebuild();
            }
        }
        if let Some((k, force)) = disclosure_change {
            let next = force.unwrap_or(!state.is_expanded(&k));
            if state.set_expanded(k, next) {
                state
                    .tree_mut()
                    .sync_hierarchy(roots, &children, self.generation);
                ui.request_rebuild();
            }
        }

        let count = state.row_count();
        let mut measured = Vec::new();
        ui.with_parent(owner, |ui| {
            row()
                .width_full()
                .height(header_h)
                .padding_x(8.)
                .gap(8.)
                .align(Align::Center)
                .background(Color::Control)
                .show(ui, |ui| {
                    for (ci, col) in columns.iter().enumerate() {
                        let mut cell = row().key(ci).align(Align::Center);
                        if col.width > 0. {
                            cell = cell.width(col.width);
                        } else {
                            cell = cell.grow(1.);
                        }
                        cell.show(ui, |ui| {
                            text(col.title)
                                .font_size(12.)
                                .weight(600)
                                .color(Color::Muted)
                                .show(ui);
                        });
                    }
                });
            scroll().width_full().height(body_h).show(ui, |ui| {
                for i in 0..count {
                    let Some(item) = state.item(i).cloned() else {
                        continue;
                    };
                    let key = key_fn(&item);
                    let depth = state.depth(i).unwrap_or(0);
                    let branch = state.tree_mut().is_branch(i);
                    let is_open = branch.then(|| state.is_expanded(&item));
                    let is_selected = state
                        .table
                        .selection
                        .as_ref()
                        .map_or(state.table.selected == Some(key), |set| set.contains(&key));
                    let indent = depth as f32 * 16.;
                    let row_style = BoxStyle {
                        width: Length::Percent(100.),
                        height: Length::Px(default_row_h),
                        padding: crate::Edges {
                            top: 0.,
                            right: 8.,
                            bottom: 0.,
                            left: 8.,
                        },
                        gap: 8.,
                        align: Some(Align::Center),
                        background: Some(if is_selected {
                            Color::Selection
                        } else {
                            Color::Panel
                        }),
                        ..BoxStyle::default()
                    };
                    let (row_id, (), ()) = ui.container(
                        CollectionRowSpec {
                            key: Key::of(key),
                            owner,
                            index: i,
                            selectable: true,
                            role: SemanticRole::TreeItem,
                            label: label_fn(&item).to_owned(),
                            selected: is_selected,
                            expanded: is_open,
                            controller: Rc::clone(&controller),
                            style: row_style,
                        },
                        |ui| {
                            for (ci, col) in columns.iter().enumerate() {
                                let mut cell = row().key(ci).align(Align::Center).gap(4.);
                                if col.width > 0. {
                                    cell = cell.width(col.width);
                                } else {
                                    cell = cell.grow(1.);
                                }
                                if ci == 0 {
                                    cell = cell.padding_left(indent);
                                }
                                cell.show(ui, |ui| {
                                    if ci == 0 {
                                        if let Some(open) = is_open {
                                            let _ = ui.container(
                                                RowDisclosureSpec {
                                                    owner,
                                                    index: i,
                                                    label: if open { "Collapse" } else { "Expand" },
                                                    size: 16.,
                                                    controller: Rc::clone(&controller),
                                                },
                                                |ui| {
                                                    icon(if open {
                                                        &icons::CHEVRON_DOWN
                                                    } else {
                                                        &icons::CHEVRON_RIGHT
                                                    })
                                                    .size(14., 14.)
                                                    .color(Color::Muted)
                                                    .show(ui);
                                                },
                                            );
                                        } else {
                                            column()
                                                .width(16.)
                                                .height(1.)
                                                .shrink(0.)
                                                .show(ui, |_| {});
                                        }
                                    }
                                    cell_fn(ui, &item, ci);
                                });
                            }
                        },
                    );
                    measured.push((i, row_id));
                }
            });
        });

        let mut ctrl = controller.borrow_mut();
        for (i, id) in measured {
            if let Some(rect) = ui.rect_of(id)
                && i < ctrl.row_heights.len()
            {
                ctrl.row_heights[i] = rect.height() as f32;
            }
        }
    }
}
