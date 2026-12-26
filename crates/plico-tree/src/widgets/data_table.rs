//! Virtualized data table, outline, and outline table with MyGO multi-select,
//! measured-height paging, and keyboard navigation.

use std::{cell::RefCell, collections::HashSet, hash::Hash, rc::Rc};

use plico::{
    Key as PlicoKey, KeyEvent,
    widgets::{
        OutlineState, OutlineTableState, PrefixSearch, RowSpan, TableColumnSpec, TableState,
        choose_key,
    },
};
use plico_renderer::{PointerButton, PointerPhase, SemanticNode, SemanticRole, UiEvent};

use super::branch_disclosure::{Disclosure, Target, arrow};
use super::collection_surface::{CollectionNavigation, CollectionSurface};

use crate::{
    AccessCx, Align, Color, DirtyFlags, Edges, EventCx, EventResult, Key, Length, NodeId, Ui,
    Widget, WidgetSpec,
    style::BoxStyle,
    widgets::{Flex, column, each, row, text},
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
pub(super) struct CollectionController {
    actions: Vec<CollectionAction>,
    row_heights: Option<(f32, plico::VariableHeights)>,
    body_height: f32,
    scroll_by: f32,
    reveal: Option<usize>,
    pivot: Option<usize>,
    cursor: Option<usize>,
    span: RowSpan,
    search: PrefixSearch,
}

impl CollectionController {
    pub(super) fn toggle_disclosure(&mut self, index: usize) {
        self.actions.push(CollectionAction::ToggleDisclosure(index));
    }

    fn set_body(&mut self, height: f32, count: usize, estimate: f32) {
        self.body_height = height;
        self.cursor = self.cursor.filter(|&i| i < count);
        self.pivot = self.pivot.filter(|&i| i < count);
        if let Some((previous, heights)) = &mut self.row_heights
            && *previous == estimate
        {
            heights.resize(count);
        } else {
            self.row_heights = Some((
                estimate,
                plico::VariableHeights::with_estimate(count, estimate),
            ));
        }
    }

    fn record_row_heights(&mut self, ui: &Ui<'_>, measured: Vec<(usize, NodeId)>) {
        let Some((_, heights)) = &mut self.row_heights else {
            return;
        };
        for (index, id) in measured {
            if let Some(rect) = ui.rect_of(id) {
                heights.set(index, rect.height() as f32);
            }
        }
    }

    fn page_target(
        &mut self,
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
        let (_, heights) = self.row_heights.as_mut()?;
        if down {
            let y = heights.top(from) + f64::from(page);
            let mut landed = heights.row_at(y).min(count - 1);
            if landed <= from {
                landed = (from + 1).min(count - 1);
            }
            // Snap to nearest selectable row (preferring forward, then backward).
            (landed..count)
                .find(|&i| is_selectable(i))
                .or_else(|| (from..=landed).rev().find(|&i| is_selectable(i)))
        } else {
            let y = (heights.top(from + 1) - f64::from(page)).max(0.);
            let mut landed = heights.row_at(y).min(count - 1);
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

impl CollectionNavigation for CollectionController {
    fn key_down(&mut self, ev: &KeyEvent, now: std::time::Duration) -> bool {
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
            self.actions.push(CollectionAction::Key {
                kind,
                shift: ev.modifiers.shift(),
                ctrl: ev.modifiers.control(),
            });
            return true;
        }
        let mut chars = ev.key.chars();
        if let (Some(ch), None) = (chars.next(), chars.next())
            && !ch.is_control()
        {
            self.actions.push(CollectionAction::TypeChar { ch, now });
            return true;
        }
        false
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
}

impl Widget for CollectionRowWidget {
    crate::widget::impl_taffy_box_style!(Row, layout);

    crate::widget::impl_paint_children!(style);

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
        if crate::widget::update_fields!(widget, self, role, label, selected, expanded) {
            dirty |= DirtyFlags::ACCESS;
        }
        dirty |= widget.style.update(self.style);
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
                    } else {
                        choose_key(chosen, &key, primary);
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
                    ctrl.scroll_by += delta;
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
                    ctrl.reveal = Some(next);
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
                    ctrl.reveal = Some(found);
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

fn table_header(ui: &mut Ui<'_>, columns: &[TableColumnSpec<'_>]) {
    row()
        .width_full()
        .height(f32::from(ui.theme().metrics.collection_row_height))
        .padding_x(8.)
        .gap(8.)
        .align(Align::Center)
        .background(Color::Control)
        .show(ui, |ui| {
            for (index, column) in columns.iter().enumerate() {
                table_cell(index, column).show(ui, |ui| {
                    text(column.title)
                        .font_size(12.)
                        .weight(600)
                        .color(Color::Muted)
                        .show(ui);
                });
            }
        });
}

fn table_cell(index: usize, column: &TableColumnSpec<'_>) -> Flex {
    let cell = row().key(index).align(Align::Center);
    if column.width > 0. {
        cell.width(column.width)
    } else {
        cell.grow(1.)
    }
}

fn row_disclosure(
    ui: &mut Ui<'_>,
    owner: NodeId,
    index: usize,
    expanded: Option<bool>,
    controller: &Rc<RefCell<CollectionController>>,
) {
    if let Some(open) = expanded {
        ui.container(
            Disclosure {
                owner,
                label: if open { "Collapse" } else { "Expand" },
                size: 16.,
                target: Target::Collection {
                    controller: Rc::clone(controller),
                    index,
                },
            },
            |ui| arrow(open, plico::Direction::Ltr).show(ui, 14., Color::Muted),
        );
    } else {
        column().width(16.).height(1.).shrink(0.).show(ui, |_| {});
    }
}

/// Owned virtualized data table builder backed by [`TableState`].
#[must_use = "call .rows(...) to render"]
pub struct DataTable {
    height: f32,
    aria_label: String,
    section_header: Option<Box<dyn Fn(usize) -> bool>>,
}

pub fn data_table() -> DataTable {
    DataTable {
        height: 240.,
        aria_label: "Table".into(),
        section_header: None,
    }
}

impl DataTable {
    plico::builder_setters! {
        height(height: f32) => height = height.max(32.);
        aria_label(label: impl Into<String>) => aria_label = label.into();
    }

    pub fn section_headers(mut self, predicate: impl Fn(usize) -> bool + 'static) -> Self {
        self.section_header = Some(Box::new(predicate));
        self
    }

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
        let body = CollectionBody::mount(
            ui,
            SemanticRole::Table,
            self.aria_label,
            self.height,
            Some(columns),
        );

        let is_header = |i: usize| self.section_header.as_ref().is_some_and(|f| f(i));
        let is_selectable = |i: usize| !is_header(i);

        {
            let mut ctrl = body.controller.borrow_mut();
            ctrl.set_body(
                body.height,
                count,
                f32::from(ui.theme().metrics.collection_row_height),
            );
            if process_collection_actions(
                &mut ctrl,
                count,
                f32::from(ui.theme().metrics.collection_row_height),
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

        body.show(ui, count, &key_fn, false, |ui, i, measured| {
            let key = key_fn(i);
            let header = is_header(i);
            let is_selected = !header && row_selected(&state.selected, &state.selection, &key);
            let mut row_style = collection_row_style(
                Length::Auto,
                Edges::new(4., 8., 4., 8.),
                8.,
                is_selected,
                header,
            );
            row_style.min_height = Length::Px(f32::from(ui.theme().metrics.collection_row_height));
            let (row_id, (), ()) = ui.container(
                CollectionRowSpec {
                    key: Key::of(key),
                    owner: body.owner,
                    index: i,
                    selectable: !header,
                    role: SemanticRole::Row,
                    label: label_fn(i),
                    selected: is_selected,
                    expanded: None,
                    controller: Rc::clone(&body.controller),
                    style: row_style,
                },
                |ui| {
                    for (ci, col) in columns.iter().enumerate() {
                        table_cell(ci, col).show(ui, |ui| {
                            cell_fn(ui, i, ci);
                        });
                    }
                },
            );
            measured.push((i, row_id));
        });
    }
}

fn outline_actions<K: Clone + Eq + Hash, S: Clone + Eq + Hash>(
    ui: &mut Ui<'_>,
    controller: &mut CollectionController,
    items: &OutlineState<K>,
    selected: &mut Option<S>,
    selection: &mut Option<HashSet<S>>,
    key: impl Fn(&K) -> S,
    label: impl Fn(&K) -> String,
) -> Option<(K, Option<bool>)> {
    let mut request = None;
    if process_collection_actions(
        controller,
        items.row_count(),
        f32::from(ui.theme().metrics.collection_row_height),
        selected,
        selection,
        |_| true,
        |i| items.item(i).map(&key),
        |i| items.item(i).map_or_else(String::new, &label),
        |i, force| {
            if let Some(item) = items.item(i) {
                request = Some((item.clone(), force));
            }
        },
    ) {
        ui.request_rebuild();
    }
    request
}

fn apply_outline_disclosure<'a, K: Clone + Eq + Hash + 'a>(
    ui: &mut Ui<'_>,
    state: &mut OutlineState<K>,
    request: Option<(K, Option<bool>)>,
    roots: &'a [K],
    children: &impl Fn(&K) -> Option<&'a [K]>,
    generation: Option<u64>,
) {
    if let Some((item, force)) = request {
        let open = force.unwrap_or_else(|| !state.is_expanded(&item));
        if state.set_expanded(item, open) {
            state.sync_hierarchy(roots, children, generation);
            ui.request_rebuild();
        }
    }
}

fn collection_row_style(
    height: Length,
    padding: Edges<f32>,
    gap: f32,
    selected: bool,
    header: bool,
) -> BoxStyle {
    BoxStyle {
        width: Length::Percent(100.),
        height,
        padding,
        gap,
        align: Some(Align::Center),
        background: Some(if header {
            Color::Surface
        } else if selected {
            Color::Selection
        } else {
            Color::Panel
        }),
        ..BoxStyle::default()
    }
}

fn row_selected<K: Eq + Hash>(
    selected: &Option<K>,
    selection: &Option<HashSet<K>>,
    key: &K,
) -> bool {
    selection
        .as_ref()
        .map_or(selected.as_ref() == Some(key), |set| set.contains(key))
}

struct CollectionBody<'a> {
    owner: NodeId,
    controller: Rc<RefCell<CollectionController>>,
    height: f32,
    columns: Option<&'a [TableColumnSpec<'a>]>,
}

impl<'a> CollectionBody<'a> {
    fn mount(
        ui: &mut Ui<'_>,
        role: SemanticRole,
        label: String,
        height: f32,
        columns: Option<&'a [TableColumnSpec<'a>]>,
    ) -> Self {
        let (owner, controller) = ui.widget(CollectionSurface::<CollectionController>::new(
            role,
            label,
            BoxStyle {
                width: Length::Percent(100.),
                height: Length::Px(height),
                radius: f32::from(ui.theme().metrics.panel_radius()),
                border_width: 1.,
                border_color: Some(Color::Border),
                background: Some(Color::Panel),
                clip: true,
                ..BoxStyle::default()
            },
        ));
        let height = columns.map_or(height, |_| {
            (height - f32::from(ui.theme().metrics.collection_row_height)).max(32.)
        });
        Self {
            owner,
            controller,
            height,
            columns,
        }
    }

    fn show(
        &self,
        ui: &mut Ui<'_>,
        count: usize,
        key: &dyn Fn(usize) -> PlicoKey,
        fixed: bool,
        mut row: impl FnMut(&mut Ui<'_>, usize, &mut Vec<(usize, NodeId)>),
    ) {
        let (reveal, delta) = {
            let mut ctrl = self.controller.borrow_mut();
            (ctrl.reveal.take(), std::mem::take(&mut ctrl.scroll_by))
        };
        let mut measured = Vec::new();
        ui.with_parent(self.owner, |ui| {
            if let Some(columns) = self.columns {
                table_header(ui, columns);
            }
            let height = f32::from(ui.theme().metrics.collection_row_height);
            let rows = each(0..count)
                .key(key)
                .height(self.height)
                .reveal(reveal)
                .scroll_by(delta);
            let rows = if fixed {
                rows.item_height(height)
            } else {
                rows.estimated_item_height(height)
            };
            rows.show(ui, |ui, index| row(ui, index, &mut measured));
        });
        self.controller
            .borrow_mut()
            .record_row_heights(ui, measured);
    }

    fn show_outline<K: Clone + Eq + Hash>(
        self,
        ui: &mut Ui<'_>,
        state: &OutlineState<K>,
        key: impl Fn(&K) -> PlicoKey,
        label: impl Fn(&K) -> String,
        selected: impl Fn(&K, PlicoKey) -> bool,
        mut content: impl FnMut(&mut Ui<'_>, &K, usize),
    ) {
        let owner = self.owner;
        let controller = &self.controller;
        let columns = self.columns;
        self.show(
            ui,
            state.row_count(),
            &|i| key(state.item(i).expect("visible outline row")),
            true,
            |ui, i, measured| {
                let item = state.item(i).expect("visible outline row");
                let item_key = key(item);
                let is_open = state.is_branch(i).then(|| state.is_expanded(item));
                let selected = selected(item, item_key);
                let indent = state.depth(i).unwrap_or(0) as f32 * 16.;
                let (left, gap) = if columns.is_some() {
                    (8., 8.)
                } else {
                    (6. + indent, 4.)
                };
                let (id, (), ()) = ui.container(
                    CollectionRowSpec {
                        key: Key::of(item_key),
                        owner,
                        index: i,
                        selectable: true,
                        role: SemanticRole::TreeItem,
                        label: label(item),
                        selected,
                        expanded: is_open,
                        controller: Rc::clone(controller),
                        style: collection_row_style(
                            Length::Px(f32::from(ui.theme().metrics.collection_row_height)),
                            Edges::new(0., 8., 0., left),
                            gap,
                            selected,
                            false,
                        ),
                    },
                    |ui| {
                        if let Some(columns) = columns {
                            for (ci, column) in columns.iter().enumerate() {
                                let mut cell = table_cell(ci, column).gap(4.);
                                if ci == 0 {
                                    cell = cell.padding_left(indent);
                                }
                                cell.show(ui, |ui| {
                                    if ci == 0 {
                                        row_disclosure(ui, owner, i, is_open, controller);
                                    }
                                    content(ui, item, ci);
                                });
                            }
                        } else {
                            row_disclosure(ui, owner, i, is_open, controller);
                            content(ui, item, 0);
                        }
                    },
                );
                measured.push((i, id));
            },
        );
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
    plico::builder_setters! {
        height(height: f32) => height = height.max(32.);
        aria_label(label: impl Into<String>) => aria_label = label.into();
        generation(generation: u64) => generation = Some(generation);
    }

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
        let body =
            CollectionBody::mount(ui, SemanticRole::Tree, self.aria_label, self.height, None);

        let request = {
            let mut ctrl = body.controller.borrow_mut();
            let count = state.row_count();
            ctrl.set_body(
                body.height,
                count,
                f32::from(ui.theme().metrics.collection_row_height),
            );
            let mut selected = state.selected.take();
            let mut selection = state.selection.take();
            let request = outline_actions(
                ui,
                &mut ctrl,
                state,
                &mut selected,
                &mut selection,
                K::clone,
                |item| label_fn(item).to_owned(),
            );
            state.selected = selected;
            state.selection = selection;
            request
        };
        apply_outline_disclosure(ui, state, request, roots, &children, self.generation);
        body.show_outline(
            ui,
            state,
            key_fn,
            |item| label_fn(item).to_owned(),
            |item, _| row_selected(&state.selected, &state.selection, item),
            |ui, item, _| row_fn(ui, item),
        );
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
    plico::builder_setters! {
        height(height: f32) => height = height.max(32.);
        aria_label(label: impl Into<String>) => aria_label = label.into();
        generation(generation: u64) => generation = Some(generation);
    }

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
        cell_fn: impl FnMut(&mut Ui<'_>, &K, usize),
    ) {
        state
            .tree_mut()
            .sync_hierarchy(roots, &children, self.generation);
        let body = CollectionBody::mount(
            ui,
            SemanticRole::Tree,
            self.aria_label,
            self.height,
            Some(columns),
        );

        let request = {
            let mut ctrl = body.controller.borrow_mut();
            let count = state.row_count();
            ctrl.set_body(
                body.height,
                count,
                f32::from(ui.theme().metrics.collection_row_height),
            );
            let mut selected = state.table.selected.take();
            let mut selection = state.table.selection.take();
            let request = outline_actions(
                ui,
                &mut ctrl,
                state.tree(),
                &mut selected,
                &mut selection,
                &key_fn,
                |item| label_fn(item).to_owned(),
            );
            state.table.selected = selected;
            state.table.selection = selection;
            request
        };
        apply_outline_disclosure(
            ui,
            state.tree_mut(),
            request,
            roots,
            &children,
            self.generation,
        );
        body.show_outline(
            ui,
            state.tree(),
            key_fn,
            |item| label_fn(item).to_owned(),
            |_, key| row_selected(&state.table.selected, &state.table.selection, &key),
            cell_fn,
        );
    }
}
