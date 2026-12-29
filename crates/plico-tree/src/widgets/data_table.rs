//! Virtualized data table, outline, and outline table with MyGO multi-select,
//! measured-height paging, and keyboard navigation.

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use crate::widget::prelude::*;
use plico::{
    Key as PlicoKey, KeyEvent,
    widgets::{OutlineState, PrefixSearch, RowSpan, TableColumnSpec, TableState, choose_key},
};

use super::branch_disclosure::{Disclosure, Target, arrow};
use super::collection_surface::{CollectionNavigation, CollectionSurface};

use crate::widgets::{EachSource, Flex, column, control_row, each, row, text};

#[derive(Clone, Copy)]
enum CollectionAction {
    Click(usize, Modifiers),
    ToggleDisclosure(usize),
    Move(RowMove, Modifiers),
    SetExpanded(bool),
    Space(Modifiers),
    TypeChar(char, Duration),
}

#[derive(Clone, Copy)]
enum RowMove {
    Down,
    Up,
    Home,
    End,
    PageDown,
    PageUp,
}

#[derive(Default)]
pub(super) struct CollectionController {
    actions: Vec<CollectionAction>,
    viewport: Option<NodeId>,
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

    fn set_body(&mut self, height: f32, count: usize) {
        self.body_height = height;
        self.cursor = self.cursor.filter(|&i| i < count);
        self.pivot = self.pivot.filter(|&i| i < count);
    }

    fn page_target(
        &self,
        ui: &mut Ui<'_>,
        from: usize,
        down: bool,
        count: usize,
        is_selectable: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let height = f32::from(ui.theme().metrics.collection_row_height);
        let page = f64::from(self.body_height.max(height));
        let delta = if down { page } else { -page };
        let edge = from + usize::from(!down);
        // The scroll owns all measurements, including width invalidation. Fixed
        // outlines need no per-row storage or post-layout pass.
        let mut landed = self
            .viewport
            .and_then(|id| ui.tree.get_widget_mut::<super::ScrollWidget>(id))
            .and_then(|scroll| scroll.row_at_offset(edge, delta))
            .unwrap_or_else(|| (edge as f64 + delta / f64::from(height)) as usize)
            .min(count - 1);
        if down {
            if landed <= from {
                landed = (from + 1).min(count - 1);
            }
            // Snap to nearest selectable row (preferring forward, then backward).
            (landed..count)
                .find(|&i| is_selectable(i))
                .or_else(|| (from..=landed).rev().find(|&i| is_selectable(i)))
        } else {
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
    fn key_down(&mut self, ev: &KeyEvent, now: Duration) -> bool {
        use CollectionAction::*;
        use RowMove::*;
        let m = ev.modifiers;
        let action = match ev.key.as_str() {
            "ArrowDown" => Move(Down, m),
            "ArrowUp" => Move(Up, m),
            "Home" => Move(Home, m),
            "End" => Move(End, m),
            "PageDown" => Move(PageDown, m),
            "PageUp" => Move(PageUp, m),
            " " | "Space" => Space(m),
            "ArrowRight" => SetExpanded(true),
            "ArrowLeft" => SetExpanded(false),
            _ => match ev.character() {
                Some(ch) => TypeChar(ch, now),
                None => return false,
            },
        };
        self.actions.push(action);
        true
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

impl CollectionRowWidget {
    // Each already provides a stable keyed parent for every visible row.
    fn show(self, ui: &mut Ui<'_>, cells: impl FnOnce(&mut Ui<'_>)) {
        ui.container(self, cells);
    }
}

impl Widget for CollectionRowWidget {
    crate::widget::impl_taffy_box_style!(Row, paint);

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
            self.controller
                .borrow_mut()
                .actions
                .push(CollectionAction::Click(self.index, ev.modifiers));
            return EventResult::REBUILD;
        }
        EventResult::IGNORED
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(self.role, &self.label);
        if self.selectable {
            node.states.selected = Some(self.selected);
        }
        node.states.expanded = self.expanded;
    }
}

impl WidgetSpec for CollectionRowWidget {
    retain_fields!(Self {
        STYLE => style;
        SYNC => owner, index, selectable, controller;
        ACCESS => role, label, selected, expanded;
    });
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared collection behavior takes each row operation explicitly"
)]
fn process_collection_actions<K: Clone + Eq + Hash>(
    ctrl: &mut CollectionController,
    count: usize,
    ui: &mut Ui<'_>,
    selected: &mut Option<K>,
    selection: &mut Option<HashSet<K>>,
    is_selectable: impl Fn(usize) -> bool,
    key_at: impl Fn(usize) -> Option<K>,
    label_at: impl Fn(usize) -> String,
    mut on_disclosure: impl FnMut(usize, Option<bool>),
) {
    let actions = std::mem::take(&mut ctrl.actions);
    if actions.is_empty() || count == 0 {
        return;
    }
    let mac = cfg!(target_os = "macos");
    let mut changed = false;

    use CollectionAction::*;
    use RowMove::*;
    let is_selectable = |i| i < count && is_selectable(i);
    let selectable_key = |i| is_selectable(i).then(|| key_at(i)).flatten();
    for action in actions {
        // Resolve the destination first. Mouse and keyboard share one selection
        // policy, but only keyboard navigation should reveal an offscreen row.
        let (index, extend_from, additive) = match action {
            ToggleDisclosure(index) => {
                on_disclosure(index, None);
                changed = true;
                continue;
            }
            Click(index, modifiers) => {
                if !is_selectable(index) {
                    continue;
                }
                let anchor = modifiers.shift().then_some(ctrl.cursor.unwrap_or(index));
                (index, anchor, modifiers.contains(Modifiers::PRIMARY))
            }
            Space(modifiers) => {
                let Some(index) = ctrl.cursor else {
                    continue;
                };
                if mac || !modifiers.control() || !is_selectable(index) || selection.is_none() {
                    continue;
                }
                (index, None, true)
            }
            SetExpanded(open) => {
                if let Some(index) = ctrl.cursor {
                    on_disclosure(index, Some(open));
                    changed = true;
                }
                continue;
            }
            Move(kind @ (PageDown | PageUp), modifiers) if mac && !modifiers.shift() => {
                let page = ctrl
                    .body_height
                    .max(f32::from(ui.theme().metrics.collection_row_height));
                ctrl.scroll_by += if matches!(kind, PageDown) {
                    page
                } else {
                    -page
                };
                changed = true;
                continue;
            }
            Move(kind, modifiers) => {
                let current = ctrl.cursor.unwrap_or(0);
                let target = match kind {
                    Down => (current + 1..count).find(|&i| is_selectable(i)),
                    Up => (0..current).rev().find(|&i| is_selectable(i)),
                    Home => (0..count).find(|&i| is_selectable(i)),
                    End => (0..count).rev().find(|&i| is_selectable(i)),
                    PageDown | PageUp => ctrl.page_target(
                        ui,
                        current,
                        matches!(kind, PageDown),
                        count,
                        is_selectable,
                    ),
                };
                let Some(next) = target else {
                    continue;
                };
                ctrl.cursor = Some(next);
                ctrl.reveal = Some(next);
                if modifiers.control() && !modifiers.shift() && !mac {
                    changed = true;
                    continue;
                }
                (next, modifiers.shift().then_some(current), false)
            }
            TypeChar(ch, now) => {
                let Some(found) = ctrl.search.find(ch, now, ctrl.cursor, count, |i| {
                    is_selectable(i).then(|| label_at(i))
                }) else {
                    continue;
                };
                ctrl.cursor = Some(found);
                ctrl.reveal = Some(found);
                ctrl.pivot = Some(found);
                ctrl.span = RowSpan::default();
                changed = true;
                (found, None, false)
            }
        };
        let Some(key) = key_at(index) else {
            continue;
        };
        ctrl.cursor = Some(index);
        if let (Some(chosen), Some(anchor)) = (selection.as_mut(), extend_from) {
            let pivot = *ctrl.pivot.get_or_insert(anchor);
            ctrl.span
                .extend(chosen, pivot, index, selectable_key, additive, mac);
        } else {
            ctrl.pivot = Some(index);
            if let Some(chosen) = selection.as_mut() {
                choose_key(chosen, &key, additive);
                ctrl.span = RowSpan::default();
            }
        }
        *selected = Some(key);
        changed = true;
    }
    ui.request_rebuild_if(changed);
}

#[rustfmt::skip]
fn table_header(ui: &mut Ui<'_>, columns: &[TableColumnSpec<'_>]) {
    control_row(8.).size(FULL, f32::from(ui.theme().metrics.collection_row_height)).padding_x(8.)
        .background(Color::Control).show(ui, |ui| {
            for (index, column) in columns.iter().enumerate() {
                table_cell(index, column).show(ui, |ui| {
                    text(column.title).font_size(12.).weight(600).color(Color::Muted).show(ui);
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
        column().size(16., 1.).shrink(0.).show_empty(ui);
    }
}

/// Virtualized table over the same ranges and borrowed collections as [each].
#[must_use = "call .show(...) to render"]
pub struct DataTable<'a, S: EachSource, K, L> {
    items: S,
    key: K,
    label: L,
    height: f32,
    aria_label: String,
    section_header: Option<Box<dyn Fn(S::Item) -> bool + 'a>>,
}

pub fn data_table<'a, S, K, L>(items: S, key: K, label: L) -> DataTable<'a, S, K, L>
where
    S: EachSource,
    K: Fn(S::Item) -> PlicoKey,
    L: Fn(S::Item) -> String,
{
    DataTable {
        items,
        key,
        label,
        height: 240.,
        aria_label: "Table".into(),
        section_header: None,
    }
}

impl<'a, S, K, L> DataTable<'a, S, K, L>
where
    S: EachSource,
    K: Fn(S::Item) -> PlicoKey,
    L: Fn(S::Item) -> String,
{
    plico::builder_setters! {
        height(height: f32) => height = height.max(32.);
        aria_label(label: impl Into<String>) => aria_label = label.into();
        section_headers(predicate: impl Fn(S::Item) -> bool + 'a) => section_header = Some(Box::new(predicate));
    }

    pub fn show(
        self,
        ui: &mut Ui<'_>,
        state: &mut TableState,
        columns: &[TableColumnSpec<'_>],
        mut cell: impl FnMut(&mut Ui<'_>, S::Item, usize),
    ) where
        S::Item: Copy,
    {
        let count = self.items.count();
        let key_fn = |i| (self.key)(self.items.item(i));
        let body = CollectionBody::mount(
            ui,
            SemanticRole::Table,
            self.aria_label,
            self.height,
            count,
            Some(columns),
        );

        let is_header = |item| self.section_header.as_ref().is_some_and(|f| f(item));

        {
            let mut ctrl = body.controller.borrow_mut();
            process_collection_actions(
                &mut ctrl,
                count,
                ui,
                &mut state.selected,
                &mut state.selection,
                |i| !is_header(self.items.item(i)),
                |i| Some(key_fn(i)),
                |i| (self.label)(self.items.item(i)),
                |_, _| {},
            );
        }

        body.show(ui, count, &key_fn, false, |ui, i| {
            let item = self.items.item(i);
            let key = (self.key)(item);
            let header = is_header(item);
            let is_selected = !header && row_selected(&state.selected, &state.selection, &key);
            let mut row_style =
                collection_row_style(Length::Auto, Edges::from([4., 8.]), 8., is_selected, header);
            row_style.min_height = Length::Px(f32::from(ui.theme().metrics.collection_row_height));
            CollectionRowWidget {
                owner: body.owner,
                index: i,
                selectable: !header,
                role: SemanticRole::Row,
                label: (self.label)(item),
                selected: is_selected,
                expanded: None,
                controller: Rc::clone(&body.controller),
                style: row_style,
            }
            .show(ui, |ui| {
                for (ci, col) in columns.iter().enumerate() {
                    table_cell(ci, col).show(ui, |ui| {
                        cell(ui, item, ci);
                    });
                }
            })
        });
    }
}

fn collection_row_style(
    height: Length,
    padding: Edges<f32>,
    gap: f32,
    selected: bool,
    header: bool,
) -> BoxStyle {
    BoxStyle::default()
        .size(FULL, height)
        .padding(padding)
        .gap(gap)
        .align(Align::Center)
        .background(if header {
            Color::Surface
        } else if selected {
            Color::Selection
        } else {
            Color::Panel
        })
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
        count: usize,
        columns: Option<&'a [TableColumnSpec<'a>]>,
    ) -> Self {
        let (owner, controller) = ui.widget(CollectionSurface::<CollectionController>::new(
            role,
            label,
            BoxStyle::default()
                .size(FULL, height)
                .radius(f32::from(ui.theme().metrics.panel_radius()))
                .border(1., Color::Border)
                .background(Color::Panel)
                .clip(true),
        ));
        let height = columns.map_or(height, |_| {
            (height - f32::from(ui.theme().metrics.collection_row_height)).max(32.)
        });
        controller.borrow_mut().set_body(height, count);
        Self {
            owner,
            controller,
            height,
            columns,
        }
    }

    #[rustfmt::skip]
    fn show<K: Hash>(
        &self,
        ui: &mut Ui<'_>,
        count: usize,
        key: &dyn Fn(usize) -> K,
        fixed: bool,
        row: impl FnMut(&mut Ui<'_>, usize),
    ) {
        let (reveal, delta) = {
            let mut ctrl = self.controller.borrow_mut();
            (ctrl.reveal.take(), std::mem::take(&mut ctrl.scroll_by))
        };
        let viewport = ui.with_parent(self.owner, |ui| {
            if let Some(columns) = self.columns {
                table_header(ui, columns);
            }
            let height = f32::from(ui.theme().metrics.collection_row_height);
            let rows = each(0..count).key(key).height(self.height).reveal(reveal).scroll_by(delta);
            let rows = if fixed { rows.item_height(height) } else { rows.estimated_item_height(height) };
            rows.show(ui, row)
        });
        self.controller.borrow_mut().viewport = Some(viewport);
    }
}

/// A single hierarchy can be shown as rows or as a table. The same business
/// key identifies retained rows, expansion and selection in both presentations.
#[must_use = "call .show(...) or .show_cells(...) to render"]
pub struct Outline<'a, K, C, L> {
    roots: &'a [K],
    children: C,
    label: L,
    height: f32,
    aria_label: Option<String>,
    generation: Option<u64>,
}

pub fn outline<'a, K, C, L>(roots: &'a [K], children: C, label: L) -> Outline<'a, K, C, L>
where
    K: Clone + Eq + Hash,
    C: Fn(&K) -> Option<&'a [K]>,
    L: Fn(&K) -> &'a str,
{
    Outline {
        roots,
        children,
        label,
        height: 200.,
        aria_label: None,
        generation: None,
    }
}

impl<'a, K, C, L> Outline<'a, K, C, L>
where
    K: Clone + Eq + Hash,
    C: Fn(&K) -> Option<&'a [K]>,
    L: Fn(&K) -> &'a str,
{
    plico::builder_setters! {
        height(height: f32) => height = height.max(32.);
        aria_label(label: impl Into<String>) => aria_label = Some(label.into());
        generation(generation: u64) => generation = Some(generation);
    }

    pub fn show(
        self,
        ui: &mut Ui<'_>,
        state: &mut OutlineState<K>,
        mut row: impl FnMut(&mut Ui<'_>, &K),
    ) {
        self.render(ui, state, None, |ui, item, _| row(ui, item));
    }

    /// Render one cell per column. Indentation and disclosure precede the first cell.
    pub fn show_cells(
        self,
        ui: &mut Ui<'_>,
        state: &mut OutlineState<K>,
        columns: &[TableColumnSpec<'_>],
        cell: impl FnMut(&mut Ui<'_>, &K, usize),
    ) {
        self.render(ui, state, Some(columns), cell);
    }

    #[rustfmt::skip]
    fn render(
        self,
        ui: &mut Ui<'_>,
        state: &mut OutlineState<K>,
        columns: Option<&[TableColumnSpec<'_>]>,
        mut content: impl FnMut(&mut Ui<'_>, &K, usize),
    ) {
        let Self {
            roots,
            children,
            label,
            height,
            aria_label,
            generation,
        } = self;
        state.sync_hierarchy(roots, &children, generation);
        let name = if columns.is_some() { "Outline table" } else { "Outline" };
        let body = CollectionBody::mount(ui, SemanticRole::Tree, aria_label.unwrap_or_else(|| name.into()), height,
            state.row_count(), columns);
        let controller = &body.controller;
        let mut selected = state.selected.take();
        let mut selection = state.selection.take();
        let mut disclosure = None;
        process_collection_actions(
            &mut controller.borrow_mut(),
            state.row_count(),
            ui,
            &mut selected,
            &mut selection,
            |_| true,
            |i| state.item(i).cloned(),
            |i| {
                state.item(i).map_or_else(String::new, |item| label(item).to_owned())
            },
            |i, force| disclosure = state.item(i).map(|item| (item.clone(), force)),
        );
        state.selected = selected;
        state.selection = selection;
        if let Some((item, force)) = disclosure {
            let open = force.unwrap_or_else(|| !state.is_expanded(&item));
            if state.set_expanded(item, open) {
                state.sync_hierarchy(roots, &children, generation);
                ui.request_rebuild();
            }
        }
        let item_at = |i| state.item(i).expect("visible outline row");
        body.show(ui, state.row_count(), &item_at, true, |ui, i| {
            let item = item_at(i);
            let is_open = state.is_branch(i).then(|| state.is_expanded(item));
            let selected = row_selected(&state.selected, &state.selection, item);
            let indent = state.depth(i).unwrap_or(0) as f32 * 16.;
            let (left, gap) = if columns.is_some() { (8., 8.) } else { (6. + indent, 4.) };
            CollectionRowWidget {
                owner: body.owner,
                index: i,
                selectable: true,
                role: SemanticRole::TreeItem,
                label: label(item).to_owned(),
                selected,
                expanded: is_open,
                controller: Rc::clone(controller),
                style: collection_row_style(Length::Px(f32::from(ui.theme().metrics.collection_row_height)),
                    Edges::new(0., 8., 0., left), gap, selected, false),
            }.show(ui, |ui| {
                if let Some(columns) = columns {
                    for (ci, column) in columns.iter().enumerate() {
                        table_cell(ci, column).gap(4.).when(ci == 0, |cell| cell.padding_left(indent)).show(ui, |ui| {
                            if ci == 0 {
                                row_disclosure(ui, body.owner, i, is_open, controller);
                            }
                            content(ui, item, ci);
                        });
                    }
                } else {
                    row_disclosure(ui, body.owner, i, is_open, controller);
                    content(ui, item, 0);
                }
            })
        });
    }
}
