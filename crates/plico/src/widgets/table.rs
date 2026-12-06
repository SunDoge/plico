//! Virtual table based on MyGO ui/table.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
mod cell_selection;
#[cfg(test)]
mod profile;
use super::collection::{DraggedItems, PrefixSearch, RowSpan};
use crate::{
    CollectionEvent, Key, Layout, TableColumnControl, TableColumnInput, WidgetRole, prelude::*,
};
use cell_selection::{CellDrag, KeyboardCellMove};
pub use cell_selection::{TableCellRange, TableCellsStyle};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    ops::Range,
};

/// A named column in a virtual table. IDs must be unique among the columns.
#[derive(Clone, Copy, Debug)]
pub struct TableColumnSpec<'a> {
    pub id: &'static str,
    pub title: &'a str,
    /// Zero shares the space left by other columns.
    pub width: f32,
    pub min_width: f32,
    /// Zero disables the upper limit.
    pub max_width: f32,
    pub align: Justify,
    pub sortable: bool,
    /// Row title. With cell selection enabled, selects the entire row.
    pub row_header: bool,
    pub fixed: bool,
    /// Pin this column when it has a definite width and all preceding
    /// displayed columns are also frozen and have definite widths.
    pub frozen: bool,
}

impl<'a> TableColumnSpec<'a> {
    pub const fn new(id: &'static str, title: &'a str) -> Self {
        Self {
            id,
            title,
            width: 0.,
            min_width: 16.,
            max_width: 0.,
            align: Justify::Start,
            sortable: false,
            row_header: false,
            fixed: false,
            frozen: false,
        }
    }

    fn clamp(self, width: f32) -> f32 {
        let min = self.min_width.max(16.);
        let max = if self.max_width > 0. {
            self.max_width.max(min)
        } else {
            f32::MAX
        };
        width.clamp(min, max)
    }
}

/// The application sorts its data using these fields in primary-first order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableSort {
    pub column: &'static str,
    pub descending: bool,
}

/// Caller-owned column preferences. Columns missing here use their defaults.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableLayout {
    pub order: Vec<&'static str>,
    pub widths: HashMap<&'static str, f32>,
}

impl TableLayout {
    // Like MyGO's TableLayout.arrange, column identity comes before geometry.
    // Without saved ordering the declaration already supplies the display order.
    fn column_order<'a>(
        &'a self,
        columns: &'a [TableColumnSpec<'_>],
    ) -> impl Iterator<Item = usize> + 'a {
        let mut movable = if self.order.is_empty() {
            Vec::new()
        } else {
            let by_id: HashMap<_, _> = columns
                .iter()
                .enumerate()
                .map(|(i, column)| (column.id, i))
                .collect();
            let mut seen = vec![false; columns.len()];
            let mut movable = Vec::with_capacity(columns.len());
            for index in self
                .order
                .iter()
                .filter_map(|id| by_id.get(id).copied())
                .chain(0..columns.len())
            {
                if !columns[index].fixed && !std::mem::replace(&mut seen[index], true) {
                    movable.push(index);
                }
            }
            movable
        }
        .into_iter();
        columns.iter().enumerate().map(move |(index, column)| {
            if column.fixed {
                index
            } else {
                movable.next().unwrap_or(index)
            }
        })
    }

    fn resolve(&self, columns: &[TableColumnSpec<'_>], available: f32) -> Vec<Resolved> {
        let mut resolved = Vec::with_capacity(columns.len());
        let mut fixed = 0.;
        let mut flexible = 0_usize;
        for (index, column) in columns.iter().enumerate() {
            let preference = if column.fixed {
                column.width
            } else {
                self.widths.get(column.id).copied().unwrap_or(column.width)
            };
            let definite = preference.is_finite() && preference > 0.;
            let width = if definite {
                column.clamp(preference)
            } else {
                0.
            };
            fixed += width;
            flexible += usize::from(!definite);
            resolved.push(Resolved {
                index,
                width,
                flexible: !definite,
                frozen_at: None,
            });
        }
        if !self.order.is_empty() {
            resolved = self
                .column_order(columns)
                .map(|index| resolved[index])
                .collect();
        }
        let share = (available - fixed).max(0.) / flexible.max(1) as f32;
        let mut frozen_start = Some(0.);
        for layout in &mut resolved {
            let column = columns[layout.index];
            if layout.flexible {
                layout.width = column.clamp(share);
            }
            layout.frozen_at = frozen_start.filter(|_| column.frozen && !layout.flexible);
            frozen_start = layout.frozen_at.map(|start| start + layout.width);
        }
        resolved
    }
}

#[derive(Clone, Copy, Debug)]
struct Resolved {
    index: usize,
    width: f32,
    flexible: bool,
    frozen_at: Option<f32>,
}

/// Shared body window. The header always declares every column.
struct ColumnWindow {
    edges: Vec<f32>,
    visible: Vec<usize>,
    first: usize,
}

impl ColumnWindow {
    fn new(
        cx: &UiContext<'_>,
        columns: &[TableColumnSpec<'_>],
        widths: &[Resolved],
        available: f32,
        keep: [Option<u64>; 3],
    ) -> Option<Self> {
        if widths.iter().any(|column| column.flexible) {
            return None;
        }
        let [offset, width] = cx.inline_scroll_viewport().unwrap_or([0., available]);
        if width <= 0. {
            return None;
        }
        let mut edges = Vec::with_capacity(widths.len() + 1);
        edges.push(0.);
        for column in widths {
            edges.push(edges.last().copied().unwrap_or(0.) + column.width);
        }
        let frozen = widths
            .iter()
            .take_while(|column| column.frozen_at.is_some())
            .count();
        let margin = width * 0.5;
        let first = frozen + edges[frozen + 1..].partition_point(|end| *end <= offset - margin);
        let end = frozen
            + edges[frozen..widths.len()].partition_point(|start| *start < offset + width + margin);
        let mut visible: Vec<_> = (0..frozen).chain(first..end).collect();
        let focus = cx
            .engine
            .focused_within_entity(cx.parent)
            .and_then(|focus| {
                std::iter::successors(Some(focus), |&entity| cx.engine.parent(entity))
                    .take_while(|&entity| entity != cx.parent)
                    .filter_map(|entity| cx.engine.node(entity)?.style.table_size_probe)
                    .last()
            });
        for id in keep.into_iter().chain([focus]).flatten() {
            if let Some(index) = widths
                .iter()
                .position(|column| column_key(columns[column.index].id) == id)
                && let Err(at) = visible.binary_search(&index)
            {
                visible.insert(at, index);
            }
        }
        Some(Self {
            edges,
            visible,
            first,
        })
    }

    fn gap(&self, cx: &mut UiContext<'_>, from: usize, to: usize, gaps: &mut [u64; 2]) {
        if from < to {
            let side = usize::from(from >= self.first);
            let key = gaps[side] * 2 + side as u64;
            gaps[side] += 1;
            column(cx)
                .key(key)
                .width(self.edges[to] - self.edges[from])
                .shrink(0.)
                .semantic_hidden(true)
                .end();
        }
    }
}

#[derive(Clone, Debug)]
struct Drag {
    from: TableLayout,
    resolved: Vec<Resolved>,
    index: usize,
    offset: f32,
}

/// Selection, sort order and column geometry are owned by the application.
#[derive(Clone, Debug, Default)]
pub struct TableState {
    pub selected: Option<Key>,
    pub selection: Option<HashSet<Key>>,
    pub cells: TableCellRange,
    pub sort: Vec<TableSort>,
    pub columns: TableLayout,
    cursor: Option<usize>,
    pivot: Option<usize>,
    pivot_key: Option<Key>,
    span: RowSpan,
    search: PrefixSearch,
    drag: Option<Drag>,
    cell_drag: Option<CellDrag>,
    row_drag: Option<DraggedItems>,
}

impl PartialEq for TableState {
    fn eq(&self, other: &Self) -> bool {
        self.selected == other.selected
            && self.selection == other.selection
            && self.cursor == other.cursor
            && self.pivot == other.pivot
            && self.pivot_key == other.pivot_key
            && self.span == other.span
            && self.search == other.search
            && self.cells == other.cells
            && self.sort == other.sort
            && self.columns == other.columns
    }
}

impl TableState {
    fn toggle_sort(&mut self, id: &'static str, modifiers: Modifiers) {
        let at = self.sort.iter().position(|order| order.column == id);
        let additive = modifiers.shift() || modifiers.primary_shortcut();
        if additive {
            match at {
                None => self.sort.push(TableSort {
                    column: id,
                    descending: false,
                }),
                Some(i) if self.sort[i].descending => {
                    self.sort.remove(i);
                }
                Some(i) => self.sort[i].descending = true,
            }
        } else {
            let descending = at == Some(0) && !self.sort[0].descending;
            self.sort.clear();
            self.sort.push(TableSort {
                column: id,
                descending,
            });
        }
    }

    fn choose(
        &mut self,
        key: &impl Fn(usize) -> Option<Key>,
        to: usize,
        modifiers: Modifiers,
    ) -> bool {
        let Some(item) = key(to) else {
            return false;
        };
        let mut changed = self.selected != Some(item);
        let mut pivot = to;
        if let Some(selection) = &mut self.selection {
            if modifiers.shift() && self.pivot.is_some() {
                pivot = self.pivot.unwrap_or(to);
                changed |= self.span.extend(
                    selection,
                    pivot,
                    to,
                    key,
                    modifiers.primary_shortcut(),
                    cfg!(target_os = "macos"),
                );
            } else {
                changed |= super::collection::choose_key(
                    selection,
                    &item,
                    !modifiers.shift() && modifiers.primary_shortcut(),
                );
            }
        }
        self.selected = Some(item);
        self.cursor = Some(to);
        if !modifiers.shift() || self.pivot.is_none() {
            self.span = RowSpan::default();
        }
        self.pivot = Some(pivot);
        self.pivot_key = key(pivot);
        changed
    }

    fn column_input(
        &mut self,
        input: TableColumnInput,
        index: usize,
        columns: &[TableColumnSpec<'_>],
        available: f32,
        direction: Direction,
    ) -> bool {
        let Some(column) = columns.get(index) else {
            return false;
        };
        match input {
            TableColumnInput::Fit(width) if !column.fixed => {
                let width = column.clamp(width);
                self.columns.widths.insert(column.id, width) != Some(width)
            }
            TableColumnInput::Sort(modifiers) if column.sortable && !column.row_header => {
                self.toggle_sort(column.id, modifiers);
                true
            }
            TableColumnInput::Drag {
                resize,
                delta,
                finished,
            } if !column.fixed => {
                if self.drag.as_ref().is_none_or(|drag| drag.index != index) {
                    self.drag = Some(Drag {
                        from: self.columns.clone(),
                        resolved: self.columns.resolve(columns, available),
                        index,
                        offset: 0.,
                    });
                }
                let drag = self.drag.as_mut().expect("initialized column gesture");
                let Some(from) = drag.resolved.iter().position(|col| col.index == index) else {
                    return false;
                };
                let sign = if direction == Direction::Rtl { -1. } else { 1. };
                let delta = delta * sign;
                let mut next = drag.from.clone();
                if resize {
                    let current = drag.resolved[from];
                    let width = column.clamp(current.width + delta);
                    if width != current.width {
                        for prior in drag.resolved[..from]
                            .iter()
                            .filter(|col| col.flexible && !columns[col.index].fixed)
                        {
                            next.widths.insert(columns[prior.index].id, prior.width);
                        }
                        next.widths.insert(column.id, width);
                    }
                } else {
                    let right = delta >= 0.;
                    let mut distance = delta.abs();
                    let mut to = from;
                    while let Some(next_index) = if right {
                        to.checked_add(1)
                    } else {
                        to.checked_sub(1)
                    } {
                        let Some(neighbor) = drag.resolved.get(next_index) else {
                            break;
                        };
                        if columns[neighbor.index].fixed || distance <= neighbor.width * 0.5 {
                            break;
                        }
                        to = next_index;
                        distance -= neighbor.width;
                    }
                    if to != from {
                        let mut order: Vec<_> = drag
                            .resolved
                            .iter()
                            .map(|col| columns[col.index].id)
                            .collect();
                        let item = order.remove(from);
                        order.insert(to, item);
                        next.order = order;
                    }
                    drag.offset = distance * if right { sign } else { -sign };
                }
                self.columns = next;
                if finished {
                    let changed = self.columns != drag.from;
                    self.drag = None;
                    return changed;
                }
                false
            }
            TableColumnInput::Cancel => {
                if let Some(drag) = self.drag.take() {
                    self.columns = drag.from;
                }
                false
            }
            _ => false,
        }
    }
}

/// A sortable virtual table with interactive column headers.
pub fn table<'u, 'e>(cx: &'u mut UiContext<'e>) -> Table<'u, 'e> {
    let direction = cx.inherited.layout.direction;
    Table {
        layout: column(cx).width_percent(100.).min_width(0.).table_root(),
        height: 240.,
        fill: false,
        row_height: None,
        section_headers: None,
        header_cell: None,
        header_menu: None,
        cell_menu: None,
        virtual_columns: false,
        cell_select: false,
        reorder_rows: false,
        drag_rows: None,
        cells_style: TableCellsStyle::default(),
        menu_keeps_selection: false,
        selectable: true,
        direction,
    }
}

type HeaderCell<'a> = dyn FnMut(&mut UiContext<'_>, usize) + 'a;
type HeaderMenu<'a> = dyn FnMut(Option<usize>) -> Vec<ContextMenuItem> + 'a;
type DragRows<'a> = dyn FnMut(&[usize]) -> Option<crate::DragValue> + 'a;
type CellMenu<'a> = dyn FnMut(usize, usize) -> Vec<ContextMenuItem> + 'a;

#[must_use = "call rows to declare the table"]
pub struct Table<'u, 'e> {
    layout: Layout<'u, 'e>,
    height: f32,
    fill: bool,
    row_height: Option<f32>,
    section_headers: Option<Box<dyn Fn(usize) -> bool + 'u>>,
    header_cell: Option<Box<HeaderCell<'u>>>,
    header_menu: Option<Box<HeaderMenu<'u>>>,
    cell_menu: Option<Box<CellMenu<'u>>>,
    virtual_columns: bool,
    cell_select: bool,
    reorder_rows: bool,
    drag_rows: Option<Box<DragRows<'u>>>,
    cells_style: TableCellsStyle,
    menu_keeps_selection: bool,
    selectable: bool,
    direction: Direction,
}

impl ImplicitKey for Table<'_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableResponse {
    pub rendered: Range<usize>,
    /// Column or sort settings were committed by the user.
    pub changed: bool,
    pub selection_changed: bool,
    pub submitted: Option<Key>,
    pub header_command: Option<TableHeaderCommand>,
    pub cell_command: Option<TableCellCommand>,
    pub reordered: Option<TableReorder>,
}

/// A row drop. Indices refer to the order before the caller moves the rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableReorder {
    pub rows: Vec<usize>,
    /// Insert before this row, or append when equal to the row count.
    pub before: usize,
}

/// A command chosen from a table's native header menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableHeaderCommand {
    /// Original column index. `None` means the empty part of the header.
    pub column: Option<usize>,
    pub command: String,
}

/// A command chosen from a table's native cell menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableCellCommand {
    /// Current data row index for the item that opened the menu.
    pub row: usize,
    pub row_key: Key,
    /// Original column index, regardless of the displayed order.
    pub column: usize,
    pub command: String,
}

pub(super) trait TableBody<'label> {
    fn count(&self) -> usize;
    fn key(&self, index: usize) -> Key;
    fn label(&self, index: usize) -> Cow<'label, str>;

    fn prepare(&mut self, _state: &mut TableState, _events: &[CollectionEvent]) -> bool {
        false
    }
    fn event(
        &mut self,
        _state: &mut TableState,
        event: CollectionEvent,
    ) -> Option<CollectionEvent> {
        Some(event)
    }
    fn details(&self, _index: usize) -> Option<super::OutlineRow> {
        None
    }
    fn reveal(&self) -> Option<usize> {
        None
    }
}

struct FlatRows<K, L> {
    count: usize,
    key: K,
    label: L,
}

impl<'label, K, L> TableBody<'label> for FlatRows<K, L>
where
    K: Fn(usize) -> Key,
    L: Fn(usize) -> Cow<'label, str>,
{
    fn count(&self) -> usize {
        self.count
    }
    fn key(&self, index: usize) -> Key {
        (self.key)(index)
    }
    fn label(&self, index: usize) -> Cow<'label, str> {
        (self.label)(index)
    }
}

impl TableState {
    pub(super) fn sync_cursor(&mut self, count: usize, key: impl Fn(usize) -> Option<Key>) {
        let locate = |id, at: Option<usize>| {
            at.filter(|&i| i < count && key(i) == Some(id))
                .or_else(|| (0..count).find(|&i| key(i) == Some(id)))
        };
        let previous = self.cursor;
        self.cursor = self.selected.and_then(|id| locate(id, self.cursor));
        if let Some(id) = self.pivot_key {
            self.pivot = locate(id, self.pivot);
            if self.pivot.is_none() {
                self.pivot_key = None;
                self.span = RowSpan::default();
            }
        } else if self.cursor != previous {
            self.pivot = self.cursor;
            self.pivot_key = self.cursor.and(self.selected);
            self.span = RowSpan::default();
        }
    }

    pub(super) fn row_cursor(&self) -> Option<usize> {
        self.cursor
    }
}

impl<'u> Table<'u, '_> {
    pub fn height(mut self, height: f32) -> Self {
        assert!(height.is_finite() && height > 0.);
        self.height = height;
        self
    }
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.layout = self.layout.width(width);
        self
    }
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }
    pub fn row_height(mut self, height: f32) -> Self {
        assert!(height.is_finite() && height > 0.);
        self.row_height = Some(height);
        self
    }
    /// Build content after a column title and any sort indicator. The
    /// callback always receives the original data column index.
    pub fn header_cell(mut self, build: impl FnMut(&mut UiContext<'_>, usize) + 'u) -> Self {
        self.header_cell = Some(Box::new(build));
        self
    }

    /// Supply the native context menu for a column, or for unused header space.
    pub fn header_menu(
        mut self,
        items: impl FnMut(Option<usize>) -> Vec<ContextMenuItem> + 'u,
    ) -> Self {
        self.header_menu = Some(Box::new(items));
        self
    }

    /// Supply the native context menu for a whole body cell. The callback
    /// receives the same data row and original column indices as the builder.
    pub fn cell_menu(
        mut self,
        items: impl FnMut(usize, usize) -> Vec<ContextMenuItem> + 'u,
    ) -> Self {
        self.cell_menu = Some(Box::new(items));
        self
    }

    /// Mark full-width, non-selectable section rows. The cell callback
    /// receives original column zero for these rows.
    pub fn section_headers(mut self, is_header: impl Fn(usize) -> bool + 'u) -> Self {
        self.section_headers = Some(Box::new(is_header));
        self
    }

    /// Build body cells around the visible horizontal range when every
    /// column has a definite width. Headers, frozen cells and the column
    /// containing keyboard focus are always mounted.
    pub fn virtual_columns(mut self, enabled: bool) -> Self {
        self.virtual_columns = enabled;
        self
    }
    /// Let users drag body rows to a new position. The application applies
    /// the drop reported in `TableResponse::reordered`.
    pub fn reorderable(mut self, enabled: bool) -> Self {
        self.reorder_rows = enabled;
        self
    }

    /// Start a same-window value drag with the rows in display order.
    /// Returning `None` leaves the original pointer press intact.
    pub fn drag_rows<T: Send + Sync + 'static>(
        mut self,
        mut value: impl FnMut(&[usize]) -> Option<T> + 'u,
    ) -> Self {
        self.drag_rows = Some(Box::new(move |rows| {
            value(rows).map(|value| std::sync::Arc::new(value) as crate::DragValue)
        }));
        self
    }

    /// Enable a selected block across rows and columns when `TableState::selection` is set.
    pub fn cell_select(mut self, enabled: bool) -> Self {
        self.cell_select = enabled;
        self
    }

    pub fn cells_style(mut self, style: TableCellsStyle) -> Self {
        self.cells_style = style;
        self
    }

    /// Keep the current selection when a cell is right-clicked.
    pub fn menu_keeps_selection(mut self, enabled: bool) -> Self {
        self.menu_keeps_selection = enabled;
        self
    }

    pub fn selectable(mut self, enabled: bool) -> Self {
        self.selectable = enabled;
        self
    }
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }
    pub fn aria_label(mut self, label: &str) -> Self {
        self.layout = self.layout.aria_label(label);
        self
    }

    /// The callback receives the data row and original column index, regardless
    /// of the user's display order. The caller applies the resulting sort order.
    pub fn rows<'label, L: Into<Cow<'label, str>>>(
        self,
        state: &mut TableState,
        columns: &[TableColumnSpec<'_>],
        count: usize,
        key: impl Fn(usize) -> Key,
        label: impl Fn(usize) -> L,
        mut build: impl FnMut(&mut UiContext<'_>, usize, usize),
    ) -> TableResponse {
        let mut body = FlatRows {
            count,
            key,
            label: |index| label(index).into(),
        };
        self.rows_body(state, columns, &mut body, |cx, _, index, column| {
            build(cx, index, column)
        })
    }

    pub(super) fn outline_semantics(mut self) -> Self {
        self.layout = self.layout.outline_root();
        self
    }

    pub(super) fn rows_body<'label, B: TableBody<'label>>(
        self,
        state: &mut TableState,
        columns: &[TableColumnSpec<'_>],
        body: &mut B,
        mut build: impl FnMut(&mut UiContext<'_>, &B, usize, usize),
    ) -> TableResponse {
        let Self {
            layout,
            height,
            fill,
            row_height,
            section_headers,
            mut header_cell,
            mut header_menu,
            mut cell_menu,
            virtual_columns,
            cell_select,
            reorder_rows,
            mut drag_rows,
            cells_style,
            menu_keeps_selection,
            selectable,
            direction,
        } = self;
        let is_header = |index| section_headers.as_ref().is_some_and(|test| test(index));
        assert!(
            !(cell_select && reorder_rows),
            "cell selection and row reordering use the same pointer gesture"
        );
        let value_drag = drag_rows.is_some();
        assert!(
            !(value_drag && (cell_select || reorder_rows)),
            "row dragging, cell selection and row reordering use the same pointer gesture"
        );
        let cell_select = cell_select && selectable && state.selection.is_some();
        layout
            .collection(
                selectable,
                selectable,
                selectable && state.selection.is_some(),
                reorder_rows,
            )
            .height(if fill { 0. } else { height })
            .grow(if fill { 1. } else { 0. })
            .direction(direction)
            .align(Align::Start)
            .scroll_x(true)
            .collection_drag_rows(value_drag)
            .table_column_count(columns.len())
            .table_cell_select(cell_select, menu_keeps_selection)
            .table_cell_menu(cell_menu.is_some())
            .clip(true)
            .children(|cx| {
                let metric = cx.theme().metrics;
                let estimated = f32::from(metric.space(8));
                let header_height = estimated;
                let page = cx.state(|| None::<crate::virtual_list::ListPage>);
                let available = cx
                    .layout_size()
                    .map_or(cx.viewport_size()[0], |size| size[0]);
                let mut response = TableResponse {
                    rendered: 0..0,
                    changed: false,
                    selection_changed: false,
                    submitted: None,
                    header_command: None,
                    cell_command: None,
                    reordered: None,
                };
                if !reorder_rows {
                    state.row_drag = None;
                }
                let events = cx.engine.take_collection_events(cx.parent);
                response.selection_changed = body.prepare(state, &events);
                if let Some(selection) = cx.context_menu_selection() {
                    let column = match selection.tag {
                        Some(Key::Static(id)) => columns.iter().position(|spec| spec.id == id),
                        _ => None,
                    };
                    if let Some(row_key) = selection.item {
                        if cell_menu.is_some()
                            && let Some(column) = column
                            && let Some(row) = (0..body.count()).find(|&row| !is_header(row) && body.key(row) == row_key)
                        {
                            response.cell_command = Some(TableCellCommand { row, row_key, column, command: selection.command });
                        }
                    } else if header_menu.is_some() && (column.is_some() || selection.tag.is_none()) {
                        response.header_command = Some(TableHeaderCommand { column, command: selection.command });
                    }
                }
                if selectable {
                    state.sync_cursor(body.count(), |index| (!is_header(index)).then(|| body.key(index)));
                }
                let mut reveal = None;
                let mut reveal_column = None;
                let mut order = cell_select.then(|| state.displayed_columns(columns));
                if let Some(order) = &order {
                    state.repair_cells(order);
                } else {
                    state.cell_drag = None;
                }
                for event in events {
                    let Some(event) = body.event(state, event) else {
                        if selectable {
                            state.sync_cursor(body.count(), |index| (!is_header(index)).then(|| body.key(index)));
                        }
                        continue;
                    };
                    let count = body.count();
                    let key = |index| (index < count && !is_header(index)).then(|| body.key(index));
                    let label = |index| body.label(index);
                    match event {
                        CollectionEvent::Rename if selectable => {
                            if let Some(index) = state.cursor.filter(|&index| key(index).is_some()) {
                                cx.engine.collection_rename.insert(cx.parent, index);
                                reveal = Some(index);
                            }
                        }
                        CollectionEvent::ReorderStarted(row) if reorder_rows => {
                            state.row_drag = key(row).map(|id| DraggedItems::new(row, id, state.selection.as_ref()));
                        }
                        CollectionEvent::DragRows(row) => {
                            if let (Some(id), Some(value)) = (key(row), &mut drag_rows) {
                                let items = DraggedItems::new(row, id, state.selection.as_ref());
                                let indices = items.rows(count, key);
                                if let Some(value) = value(&indices) {
                                    cx.engine.begin_value_drag(cx.parent, value);
                                    cx.engine.set_collection_drag_count(cx.parent, Some(indices.len()));
                                }
                            }
                        }
                        CollectionEvent::ReorderRowsFinished(before) => {
                            if let (Some(drag), Some(before)) = (state.row_drag.take(), before) {
                                let before = before.min(count);
                                response.reordered = drag.finish(count, before, key)
                                    .map(|rows| TableReorder { rows, before });
                            }
                        }
                        CollectionEvent::TableHeaderMenu { column } => {
                            let Some(menu) = &mut header_menu else { continue; };
                            let original = match column {
                                Some(id) => {
                                    let Some(index) = columns.iter().position(|spec| column_key(spec.id) == id) else { continue; };
                                    Some(index)
                                }
                                None => None,
                            };
                            cx.open_context_menu(original.map(|index| Key::Static(columns[index].id)), None, menu(original));
                        }
                        CollectionEvent::TableCellMenu { row, column } => {
                            let Some(menu) = &mut cell_menu else { continue; };
                            let Some(row_key) = key(row) else { continue; };
                            let Some(column) = columns.iter().position(|spec| column_key(spec.id) == column) else { continue; };
                            cx.open_tagged_context_menu(Some(Key::Static(columns[column].id)), Some(row_key), None, menu(row, column));
                        }
                        CollectionEvent::TableColumn { column, input } => {
                            let Some(index) = columns
                                .iter()
                                .position(|spec| column_key(spec.id) == column)
                            else {
                                if let Some(drag) = state.drag.take() {
                                    state.columns = drag.from;
                                }
                                continue;
                            };
                            if matches!(input, TableColumnInput::SelectAll) && cell_select {
                                response.selection_changed |= state.choose_all_cells(count, &key);
                            } else {
                                response.changed |=
                                    state.column_input(input, index, columns, available, direction);
                                if cell_select {
                                    order = Some(state.displayed_columns(columns));
                                }
                            }
                        }
                        CollectionEvent::TableCell { input: crate::TableCellInput::EndDrag, .. } => {
                            state.cell_drag = None;
                        }
                        CollectionEvent::TableCell { input: crate::TableCellInput::Drag { from_row, .. }, .. }
                            if key(from_row).is_none() => {
                                state.cell_drag = None;
                            }
                        CollectionEvent::TableCell { row, column, input } if key(row).is_some() => {
                            if let Some(order) = &order {
                                state.input_cell(row, input, column, order, &key, &mut response);
                            }
                        }
                        CollectionEvent::Key(ref event) if matches!(event.key.as_str(), "ArrowLeft" | "ArrowRight") && cell_select => {
                            if let Some(order) = &order {
                                state.move_cell(order, direction, KeyboardCellMove {
                                    key: &event.key, extend: event.modifiers.shift(),
                                }, &key, &mut response);
                                reveal_column = state.cells.cursor;
                            }
                        }
                        CollectionEvent::Key(ref event) if cell_select && event.modifiers.primary_shortcut()
                            && event.key_without_modifiers.eq_ignore_ascii_case("a") => {
                            response.selection_changed |= state.choose_all_cells(count, &key);
                        }
                        CollectionEvent::Key(ref key) if cfg!(target_os = "macos") && key.modifiers.is_empty() && matches!(key.key.as_str(), "PageDown" | "PageUp") => {
                            if let Some(page) = page.read().as_ref() {
                                page.scroll(cx, key.key == "PageDown");
                            }
                        }
                        event if selectable && count > 0 => {
                            let extend = matches!(&event, CollectionEvent::Key(event) if event.modifiers.shift());
                            let next = row_input(state, event, (cx.time().now, page.read().as_ref()), count, &key, &label, &mut response);
                            if cell_select && !extend && next.is_some() {
                                let before = state.cells;
                                state.cells.anchor = state.cells.cursor;
                                state.cells.all = false;
                                response.selection_changed |= state.cells != before;
                            }
                            reveal = next.or(reveal);
                        }
                        _ => {}
                    }
                }
                if !value_drag {
                    cx.engine.set_collection_drag_count(cx.parent, state.row_drag.as_ref().map(DraggedItems::count));
                }
                let count = body.count();
                let editing = cx.engine.collection_edits.get(&cx.parent).copied();
                let keep_row = editing.and_then(|(row, _)| {
                    let identity = cx.engine.nodes.get(cx.engine.parent(row)?)?.identity.key;
                    let same_row = |&index: &usize| index < count && !is_header(index) && body.key(index) == identity;
                    state.cursor.filter(same_row).or_else(|| (0..count).find(same_row))
                });
                let keep_column = editing.and_then(|(row, editor)| {
                    std::iter::successors(cx.engine.parent(editor), |&entity| cx.engine.parent(entity))
                        .take_while(|&entity| entity != row)
                        .find_map(|entity| cx.engine.node(entity)?.style.table_size_probe)
                });
                let key = |index| body.key(index);
                let label = |index| body.label(index);
                let reveal = reveal.or_else(|| body.reveal());
                let widths = state.columns.resolve(columns, available);
                let window = virtual_columns
                    .then(|| ColumnWindow::new(cx, columns, &widths, available, [
                        order.as_ref().and(state.cells.cursor).map(column_key),
                        state.cell_drag.as_ref().map(|drag| drag.from_column),
                        keep_column,
                    ]))
                    .flatten();
                let selected_columns = order.as_ref().map(|order| state.cells.indices(order));
                let focused = cx.is_focused();
                let content_width = widths.iter().map(|column| column.width).sum::<f32>();
                column(cx)
                    .key("table-content")
                    .min_width(content_width.max(available))
                    .width(content_width.max(available))
                    .height_percent(100.)
                    .shrink(0.)
                    .children(|cx| {
                        response.changed |=
                            header(cx, state, columns, &widths, HeaderLayout { height: header_height, direction, cell_select, reveal: reveal_column, menu: header_menu.is_some(), content: header_cell.as_mut() });
                        let mut row = |cx: &mut UiContext<'_>, index| {
                            if is_header(index) {
                                let metrics = cx.theme().metrics;
                                let mut section = row(cx)
                                    .key("table-section")
                                    .direction(direction)
                                    .width_percent(100.)
                                    .padding_x(f32::from(metrics.spacing) * 2.5)
                                    .padding_y(if row_height.is_some() { 0. } else { f32::from(metrics.spacing) * 1.5 })
                                    .align(Align::Center)
                                    .min_height(row_height.unwrap_or(estimated))
                                    .background(Color::Surface)
                                    .font_weight(600);
                                if let Some(height) = row_height {
                                    section = section.height(height).clip(true);
                                }
                                section.children(|cx| build(cx, body, index, 0));
                                return;
                            }
                            let identity = key(index);
                            let active = state.selected == Some(identity);
                            let selected = selectable
                                && state
                                    .selection
                                    .as_ref()
                                    .map_or(active, |keys| keys.contains(&identity));
                            let mut line = row(cx)
                                .width_percent(100.)
                                .min_height(estimated)
                                .direction(direction)
                                .align(Align::Stretch)
                                .table_row_scope()
                                .collection_item(
                                    index + 1,
                                    count,
                                    selectable.then_some(selected),
                                    active,
                                    reorder_rows || value_drag,
                                )
                                .aria_label(&label(index));
                            if let Some(details) = body.details(index) {
                                line = line.outline_item(details.depth, details.branch.then_some(details.open));
                            }
                            if let Some(height) = row_height {
                                line = line.min_height(height).height(height);
                            }
                            if cell_select {
                                let tint = if selected {
                                    cells_style.row
                                } else {
                                    (index % 2 == 1).then_some(cells_style.stripe).flatten()
                                };
                                if let Some((color, alpha)) = tint {
                                    line = line.background(color).background_alpha(alpha.clamp(0., 1.));
                                }
                            } else if selected {
                                line = if focused {
                                    line.background(Color::Accent).foreground(Color::OnAccent)
                                } else {
                                    line.background(Color::ControlPressed)
                                };
                            } else if selectable {
                                line = line.when_hovered(|line| line.background(Color::ControlHover));
                            }
                            line.children(|cx| {
                                let backing = frozen_backing(cx, &widths);
                                let mut previous = 0;
                                let mut gaps = [0; 2];
                                let count =
                                    window.as_ref().map_or(widths.len(), |w| w.visible.len());
                                for slot in 0..count {
                                    let at = if let Some(window) = &window {
                                        let at = window.visible[slot];
                                        window.gap(cx, previous, at, &mut gaps);
                                        at
                                    } else {
                                        slot
                                    };
                                    let column = &widths[at];
                                    let spec = &columns[column.index];
                                    let cell =
                                        column_cell(cx, spec, column.width).direction(direction).table_column_index(at).table_cell_menu(cell_menu.is_some());
                                    let (cell, fill) = if let Some(range) = &selected_columns {
                                        let chosen = selected && range.contains(&at)
                                            && (!spec.row_header || state.cells.all);
                                        let bg = cells_style.cell.unwrap_or(Color::Accent);
                                        let fg = cells_style.cell_text.unwrap_or(Color::OnAccent);
                                        let cursor = (focused && active && state.cells.cursor == Some(spec.id))
                                            .then_some(if chosen { fg } else { bg });
                                        let cell = cell.table_cell_selection(chosen, cursor);
                                        if chosen {
                                            (cell.background(bg).foreground(fg), bg)
                                        } else {
                                            (cell, backing)
                                        }
                                    } else {
                                        (cell, backing)
                                    };
                                    frozen_cell(cell, column, direction, fill)
                                        .children(|cx| build(cx, body, index, column.index));
                                    previous = at + 1;
                                }
                                if let Some(window) = &window {
                                    window.gap(cx, previous, widths.len(), &mut gaps);
                                }
                            });
                        };
                        let body_height = (height - header_height).max(1.);
                        response.rendered = if let Some(height) = row_height {
                            let mut list = virtual_list(cx, count, height)
                                .height(body_height)
                                .fill()
                                .width_percent(100.)
                                .keep_row(keep_row)
                                .reveal(reveal);
                            list.page = Some(page.clone());
                            if section_headers.is_some() {
                                list.rows_with_headers(&key, is_header, &mut row).rendered
                            } else {
                                list.rows(&key, &mut row).rendered
                            }
                        } else {
                            let mut list = variable_virtual_list(cx, count, estimated)
                                .height(body_height)
                                .fill()
                                .width_percent(100.)
                                .keep_row(keep_row)
                                .reveal(reveal);
                            list.page = Some(page.clone());
                            if section_headers.is_some() {
                                list.rows_with_headers(&key, is_header, &mut row).rendered
                            } else {
                                list.rows(&key, &mut row).rendered
                            }
                        };
                    });
                response
            })
            .inner
    }
}

fn column_key(id: &'static str) -> u64 {
    crate::macro_support::key_seed(Key::Static(id))
}

fn column_cell<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    spec: &TableColumnSpec<'_>,
    width: f32,
) -> Layout<'u, 'e> {
    let padding = cx.theme().metrics.space(2);
    row(cx)
        .key(spec.id)
        .table_size_probe(column_key(spec.id))
        .width(width)
        .min_width(width)
        .shrink(0.)
        .padding_x(padding)
        .align(Align::Center)
        .justify(spec.align)
        .clip(true)
        .semantic_role(if spec.row_header {
            WidgetRole::TableRowHeader
        } else {
            WidgetRole::TableCell
        })
}

fn frozen_backing(cx: &UiContext<'_>, widths: &[Resolved]) -> Color {
    if widths
        .first()
        .is_some_and(|column| column.frozen_at.is_some())
    {
        cx.opaque_background()
    } else {
        Color::Surface
    }
}

fn frozen_cell<'u, 'e>(
    cell: Layout<'u, 'e>,
    column: &Resolved,
    direction: Direction,
    backing: Color,
) -> Layout<'u, 'e> {
    if let Some(start) = column.frozen_at {
        cell.direction(direction)
            .sticky_inline_start(start)
            .background(backing)
    } else {
        cell
    }
}

struct HeaderLayout<'a, 'u> {
    height: f32,
    direction: Direction,
    cell_select: bool,
    reveal: Option<&'static str>,
    menu: bool,
    content: Option<&'a mut Box<HeaderCell<'u>>>,
}

fn header(
    cx: &mut UiContext<'_>,
    state: &mut TableState,
    columns: &[TableColumnSpec<'_>],
    widths: &[Resolved],
    HeaderLayout {
        height,
        direction,
        cell_select,
        reveal,
        menu,
        mut content,
    }: HeaderLayout<'_, '_>,
) -> bool {
    let owner = cx.engine.parent(cx.parent).unwrap_or(cx.parent);
    let mut sorted = None;
    let metrics = cx.theme().metrics;
    row(cx)
        .key("table-header")
        .table_header_menu(menu)
        .semantic_role(WidgetRole::TableRow)
        .height(height)
        .shrink(0.)
        .width_percent(100.)
        .direction(direction)
        .clip(true)
        .background(Color::Control)
        .children(|cx| {
            let backing = frozen_backing(cx, widths);
            for (index, column) in widths.iter().enumerate() {
                let spec = &columns[column.index];
                let sortable = spec.sortable && !spec.row_header;
                let select_all = cell_select && spec.row_header;
                let sort = state
                    .sort
                    .iter()
                    .enumerate()
                    .find(|(_, sort)| sort.column == spec.id);
                let cell = row(cx)
                    .key(spec.id)
                    .width(column.width)
                    .height(height)
                    .shrink(0.)
                    .position(Position::Relative);
                frozen_cell(cell, column, direction, backing).children(|cx| {
                    if reveal == Some(spec.id) {
                        cx.scroll_into_view();
                    }
                    let mut head = button_base(cx, spec.title)
                        .key("header")
                        .width(column.width)
                        .height(height)
                        .min_width(0.)
                        .shrink(0.)
                        .padding_x(metrics.space(2))
                        .align(Align::Center)
                        .gap(metrics.space(1))
                        .justify(spec.align)
                        .semantic_role(WidgetRole::ColumnHeader)
                        .table_column_index(index)
                        .table_sort(sort.map(|(_, sort)| sort.descending))
                        .tab_stop(sortable || select_all)
                        .table_column(
                            column_key(spec.id),
                            TableColumnControl::Header {
                                sortable,
                                movable: !spec.fixed,
                                select_all,
                            },
                        );
                    if sortable {
                        head = head.focus_ring_offset(-metrics.resolved_focus_ring_width());
                    }
                    if sortable || select_all {
                        head = head.hover_background(Color::ControlHover);
                    }
                    if let Some(drag) = &state.drag
                        && drag.index == column.index
                        && drag.offset != 0.
                    {
                        head = head
                            .translate(drag.offset, 0.)
                            .background(Color::ControlPressed);
                    }
                    let activated = head
                        .children(|cx| {
                            text(cx, spec.title)
                                .weight(600)
                                .min_width(0.)
                                .ellipsis(true)
                                .semantic_hidden();
                            if let Some((place, sort)) = sort {
                                let arrow = if sort.descending { "↓" } else { "↑" };
                                if state.sort.len() > 1 {
                                    text!(cx, "{}{}", arrow, place + 1).semantic_hidden();
                                } else {
                                    text(cx, arrow).semantic_hidden();
                                }
                            }
                            if let Some(build) = &mut content {
                                build(cx, column.index);
                            }
                        })
                        .response
                        .clicked();
                    if activated {
                        if sortable {
                            sorted = Some(spec.id);
                        } else if select_all {
                            cx.engine.queue_collection_event(
                                owner,
                                CollectionEvent::TableColumn {
                                    column: column_key(spec.id),
                                    input: TableColumnInput::SelectAll,
                                },
                            );
                            cx.request_rebuild();
                        }
                    }
                    if !spec.fixed {
                        let handle = button_base(cx, "")
                            .key("resize")
                            .width(8.)
                            .height(height)
                            .min_width(0.)
                            .min_height(0.)
                            .padding(0.)
                            .position(Position::Absolute)
                            .inset_top(0.)
                            .keep_pointer_focus()
                            .tab_stop(false)
                            .semantic_hidden(true)
                            .cursor(crate::CursorStyle::EwResize)
                            .table_column(column_key(spec.id), TableColumnControl::Resize)
                            .hover_background(Color::ControlHover);
                        let handle = if direction == Direction::Rtl {
                            handle.inset_left(0.)
                        } else {
                            handle.inset_right(0.)
                        };
                        handle.children(|_| {});
                    }
                });
            }
        });
    if let Some(id) = sorted {
        state.toggle_sort(id, Modifiers::empty());
        true
    } else {
        false
    }
}

fn row_input<'a>(
    state: &mut TableState,
    event: CollectionEvent,
    (now, page): (std::time::Duration, Option<&crate::virtual_list::ListPage>),
    count: usize,
    key: &impl Fn(usize) -> Option<Key>,
    label: &impl Fn(usize) -> Cow<'a, str>,
    response: &mut TableResponse,
) -> Option<usize> {
    let (index, modifiers, submitted) = match event {
        CollectionEvent::Activate {
            index,
            modifiers,
            submitted,
        } if key(index).is_some() => (index, modifiers, submitted),
        CollectionEvent::Key(event) => {
            let current = state.cursor;
            let to = match event.key.as_str() {
                "ArrowUp" => (0..current.unwrap_or(0))
                    .rfind(|&i| key(i).is_some())
                    .or_else(|| current.or_else(|| (0..count).find(|&i| key(i).is_some())))?,
                "ArrowDown" => (current.map_or(0, |i| i + 1)..count)
                    .find(|&i| key(i).is_some())
                    .or(current)?,
                "PageDown" | "PageUp" => match page {
                    Some(page) => page.target(current, event.key == "PageDown", count, |i| {
                        key(i).is_some()
                    })?,
                    None => (0..count).find(|&i| key(i).is_some())?,
                },
                "Home" => (0..count).find(|&i| key(i).is_some())?,
                "End" => (0..count).rfind(|&i| key(i).is_some())?,
                "Enter" => {
                    response.submitted = current.and_then(key);
                    return None;
                }
                "ArrowLeft" | "ArrowRight" => return None,
                " " | "Space"
                    if state.selection.is_some()
                        && !cfg!(target_os = "macos")
                        && event.modifiers == Modifiers::CONTROL =>
                {
                    current?
                }
                _ if event.modifiers.primary_shortcut()
                    && event.key_without_modifiers.eq_ignore_ascii_case("a") =>
                {
                    if let Some(selection) = &mut state.selection {
                        let previous = selection.len();
                        selection.extend((0..count).filter_map(key));
                        response.selection_changed |= previous != selection.len();
                    }
                    return None;
                }
                typed => state.search.find(typed, now, current, count, |i, prefix| {
                    key(i).is_some() && label(i).to_lowercase().starts_with(prefix)
                })?,
            };
            if state.selection.is_some()
                && !cfg!(target_os = "macos")
                && event.modifiers == Modifiers::CONTROL
                && matches!(
                    event.key.as_str(),
                    "ArrowUp" | "ArrowDown" | "Home" | "End" | "PageUp" | "PageDown"
                )
            {
                response.selection_changed |= state.cursor != Some(to);
                state.selected = key(to);
                state.cursor = Some(to);
                return Some(to);
            }
            (to, event.modifiers, false)
        }
        _ => return None,
    };
    response.selection_changed |= state.choose(key, index, modifiers);
    if submitted {
        response.submitted = key(index);
    }
    Some(index)
}
