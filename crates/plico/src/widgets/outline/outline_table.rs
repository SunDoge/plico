//! Hierarchical table sharing the table body and the outline tree model.
use super::*;
use crate::widgets::table::{
    Table, TableBody, TableCellsStyle, TableColumnSpec, TableResponse, TableState, table,
};

/// Selection and columns live on the table, expansion lives on the tree.
#[derive(Clone, Debug)]
pub struct OutlineTableState<K> {
    pub table: TableState,
    tree: OutlineState<K>,
}

impl<K: Eq + Hash> PartialEq for OutlineTableState<K> {
    fn eq(&self, other: &Self) -> bool {
        self.table == other.table && self.tree == other.tree
    }
}

impl<K> Default for OutlineTableState<K> {
    fn default() -> Self {
        Self {
            table: TableState::default(),
            tree: OutlineState::default(),
        }
    }
}

impl<K: Clone + Eq + Hash> OutlineTableState<K> {
    pub fn set_expanded(&mut self, key: K, expanded: bool) -> bool {
        self.tree.set_expanded(key, expanded)
    }

    pub fn is_expanded(&self, key: &K) -> bool {
        self.tree.is_expanded(key)
    }

    pub fn row_count(&self) -> usize {
        self.tree.row_count()
    }

    pub fn item(&self, index: usize) -> Option<&K> {
        self.tree.item(index)
    }

    pub fn depth(&self, index: usize) -> Option<usize> {
        self.tree.depth(index)
    }

    pub fn tree_mut(&mut self) -> &mut OutlineState<K> {
        &mut self.tree
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineTableResponse<K> {
    pub table: TableResponse,
    pub expansion_changed: bool,
    pub submitted: Option<K>,
}

/// A virtual table whose first data column contains an outline.
pub fn outline_table<'u, 'e>(cx: &'u mut UiContext<'e>) -> OutlineTable<'u, 'e> {
    let indent = f32::from(cx.theme().metrics.space(4));
    let direction = cx.inherited.layout.direction;
    OutlineTable {
        table: table(cx).outline_semantics(),
        indent,
        direction,
        generation: None,
        prefix: None,
    }
}

#[must_use = "call rows to declare the outline table"]
pub struct OutlineTable<'u, 'e> {
    table: Table<'u, 'e>,
    indent: f32,
    direction: Direction,
    generation: Option<u64>,
    prefix: Option<Box<Prefix<'u>>>,
}

impl ImplicitKey for OutlineTable<'_, '_> {
    fn key_of(&self) -> Key {
        self.table.key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.table = self.table.set_key(key);
        self
    }
}

impl<'u> OutlineTable<'u, '_> {
    pub fn height(mut self, height: f32) -> Self {
        self.table = self.table.height(height);
        self
    }
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.table = self.table.width(width);
        self
    }
    pub fn fill(mut self) -> Self {
        self.table = self.table.fill();
        self
    }
    pub fn row_height(mut self, height: f32) -> Self {
        self.table = self.table.row_height(height);
        self
    }
    pub fn header_cell(mut self, build: impl FnMut(&mut UiContext<'_>, usize) + 'u) -> Self {
        self.table = self.table.header_cell(build);
        self
    }
    pub fn header_menu(
        mut self,
        items: impl FnMut(Option<usize>) -> Vec<ContextMenuItem> + 'u,
    ) -> Self {
        self.table = self.table.header_menu(items);
        self
    }
    pub fn cell_menu(
        mut self,
        items: impl FnMut(usize, usize) -> Vec<ContextMenuItem> + 'u,
    ) -> Self {
        self.table = self.table.cell_menu(items);
        self
    }
    pub fn section_headers(mut self, is_header: impl Fn(usize) -> bool + 'u) -> Self {
        self.table = self.table.section_headers(is_header);
        self
    }
    pub fn virtual_columns(mut self, enabled: bool) -> Self {
        self.table = self.table.virtual_columns(enabled);
        self
    }
    pub fn drag_rows<T: Send + Sync + 'static>(
        mut self,
        value: impl FnMut(&[usize]) -> Option<T> + 'u,
    ) -> Self {
        self.table = self.table.drag_rows(value);
        self
    }
    pub fn cell_select(mut self, enabled: bool) -> Self {
        self.table = self.table.cell_select(enabled);
        self
    }
    pub fn cells_style(mut self, style: TableCellsStyle) -> Self {
        self.table = self.table.cells_style(style);
        self
    }
    pub fn menu_keeps_selection(mut self, enabled: bool) -> Self {
        self.table = self.table.menu_keeps_selection(enabled);
        self
    }
    pub fn selectable(mut self, enabled: bool) -> Self {
        self.table = self.table.selectable(enabled);
        self
    }
    pub fn reorderable(mut self, enabled: bool) -> Self {
        self.table = self.table.reorderable(enabled);
        self
    }
    pub fn direction(mut self, direction: Direction) -> Self {
        self.table = self.table.direction(direction);
        self.direction = direction;
        self
    }
    pub fn aria_label(mut self, label: &str) -> Self {
        self.table = self.table.aria_label(label);
        self
    }
    /// A nonzero revision caches flattened rows. Zero traverses the model on every declaration.
    pub fn generation(mut self, revision: u64) -> Self {
        self.generation = Some(revision);
        self
    }
    pub fn indent(mut self, indent: f32) -> Self {
        assert!(indent.is_finite() && indent >= 0.);
        self.indent = indent;
        self
    }
    /// Supply the glyph or hit target at the start of the first data column.
    pub fn prefix(mut self, build: impl FnMut(&mut UiContext<'_>, OutlineRow) + 'u) -> Self {
        self.prefix = Some(Box::new(build));
        self
    }

    /// The callback receives the original column index, including after reordering.
    #[allow(clippy::too_many_arguments)]
    pub fn rows<'a, 'label, K, L>(
        self,
        state: &mut OutlineTableState<K>,
        columns: &[TableColumnSpec<'_>],
        roots: &'a [K],
        children: impl Fn(&K) -> Option<&'a [K]>,
        key: impl Fn(&K) -> Key,
        label: impl Fn(&K) -> L,
        mut build: impl FnMut(&mut UiContext<'_>, &K, usize),
    ) -> OutlineTableResponse<K>
    where
        K: Clone + Eq + Hash + 'a,
        L: Into<Cow<'label, str>>,
    {
        let Self {
            table,
            indent,
            direction,
            generation,
            mut prefix,
        } = self;
        let mut rows = TreeRows {
            tree: &mut state.tree,
            roots,
            children,
            key,
            label: |item: &K| label(item).into(),
            direction,
            generation,
            event_items: HashMap::new(),
            previous_count: 0,
            expansion_changed: false,
            selection_changed: false,
            reveal: None,
        };
        let mut table = table.rows_body(
            &mut state.table,
            columns,
            &mut rows,
            |cx, rows, index, col| {
                let item = &rows.tree.flattened[index];
                if col == 0
                    && let Some(details) = rows.details(index)
                {
                    if let Some(prefix) = &mut prefix {
                        prefix(cx, details);
                    } else {
                        let size = f32::from(cx.theme().metrics.space(4));
                        let foreground =
                            cx.engine.node(cx.parent).map(|node| node.style.foreground);
                        let color = foreground
                            .filter(|&color| color != Color::Foreground)
                            .unwrap_or(Color::Muted);
                        outline_prefix(cx, details, indent, size, direction, color);
                    }
                }
                build(cx, &item.key, col);
            },
        );
        table.selection_changed |= rows.selection_changed;
        let submitted = table.submitted.and_then(|key| {
            rows.tree
                .flattened
                .iter()
                .find(|item| (rows.key)(&item.key) == key)
                .map(|item| item.key.clone())
        });
        OutlineTableResponse {
            table,
            expansion_changed: rows.expansion_changed,
            submitted,
        }
    }
}

struct TreeRows<'s, 'a, K, C, I, L> {
    tree: &'s mut OutlineState<K>,
    roots: &'a [K],
    children: C,
    key: I,
    label: L,
    direction: Direction,
    generation: Option<u64>,
    event_items: HashMap<usize, K>,
    previous_count: usize,
    expansion_changed: bool,
    selection_changed: bool,
    reveal: Option<K>,
}

impl<'a, K, C, I, L> TreeRows<'_, 'a, K, C, I, L>
where
    K: Clone + Eq + Hash + 'a,
    C: Fn(&K) -> Option<&'a [K]>,
    I: Fn(&K) -> Key,
{
    fn refresh(&mut self, state: &mut TableState) -> bool {
        self.tree.selected = state.selected.and_then(|key| {
            state
                .row_cursor()
                .and_then(|index| self.tree.item(index))
                .filter(|item| (self.key)(item) == key)
                .or_else(|| {
                    self.tree
                        .flattened
                        .iter()
                        .find(|row| (self.key)(&row.key) == key)
                        .map(|row| &row.key)
                })
                .cloned()
        });
        if !self
            .tree
            .refresh(self.roots, &self.children, self.generation)
        {
            return false;
        }
        let Some(parent) = &self.tree.selected else {
            return false;
        };
        let key = (self.key)(parent);
        state.selected = Some(key);
        if let Some(selection) = &mut state.selection {
            selection.clear();
            selection.insert(key);
        }
        self.reveal = Some(parent.clone());
        true
    }

    fn disclose(
        &mut self,
        state: &mut TableState,
        index: usize,
        expanded: Option<bool>,
        recursive: bool,
    ) {
        if self
            .tree
            .disclose(index, expanded, recursive, &self.children)
        {
            self.expansion_changed = true;
            self.selection_changed |= self.refresh(state);
        }
    }
}

impl<'a, 'label, K, C, I, L> TableBody<'label> for TreeRows<'_, 'a, K, C, I, L>
where
    K: Clone + Eq + Hash + 'a,
    C: Fn(&K) -> Option<&'a [K]>,
    I: Fn(&K) -> Key,
    L: Fn(&K) -> Cow<'label, str>,
{
    fn count(&self) -> usize {
        self.tree.row_count()
    }
    fn key(&self, index: usize) -> Key {
        (self.key)(&self.tree.flattened[index].key)
    }
    fn label(&self, index: usize) -> Cow<'label, str> {
        (self.label)(&self.tree.flattened[index].key)
    }
    fn details(&self, index: usize) -> Option<OutlineRow> {
        let item = self.tree.flattened.get(index)?;
        Some(OutlineRow {
            depth: item.depth,
            branch: item.branch,
            open: self.tree.is_expanded(&item.key),
        })
    }
    fn reveal(&self) -> Option<usize> {
        self.reveal.as_ref().and_then(|key| self.tree.index_of(key))
    }

    fn prepare(&mut self, state: &mut TableState, events: &[CollectionEvent]) -> bool {
        // Events refer to the last presented row order, before expansion
        // or external data changes move their targets.
        self.previous_count = self.tree.row_count();
        for event in events {
            let indices = match *event {
                CollectionEvent::DragRows(index)
                | CollectionEvent::ReorderStarted(index)
                | CollectionEvent::ReorderRowsFinished(Some(index)) => [Some(index), None],
                CollectionEvent::Activate { index, .. }
                | CollectionEvent::Disclosure { index, .. } => [Some(index), None],
                CollectionEvent::TableCellMenu { row, .. } => [Some(row), None],
                CollectionEvent::TableCell { row, ref input, .. } => [
                    Some(row),
                    match input {
                        crate::TableCellInput::Drag { from_row, .. } => Some(*from_row),
                        _ => None,
                    },
                ],
                _ => [None, None],
            };
            for index in indices.into_iter().flatten() {
                if let Some(item) = self.tree.item(index) {
                    self.event_items
                        .entry(index)
                        .or_insert_with(|| item.clone());
                }
            }
        }
        self.refresh(state)
    }

    fn event(
        &mut self,
        state: &mut TableState,
        mut event: CollectionEvent,
    ) -> Option<CollectionEvent> {
        let remap = |old: usize| {
            self.event_items
                .get(&old)
                .and_then(|key| self.tree.index_of(key))
        };
        if let Some(index) = event_index(&mut event) {
            *index = remap(*index)?;
        }
        match event {
            CollectionEvent::Disclosure {
                index,
                expanded,
                recursive,
            } => {
                self.disclose(state, index, expanded, recursive);
                None
            }
            CollectionEvent::Key(ref event)
                if matches!(event.key.as_str(), "ArrowLeft" | "ArrowRight") =>
            {
                let cursor = state.row_cursor()?;
                match self.tree.horizontal_navigation(
                    cursor,
                    &event.key,
                    self.direction,
                    !event.modifiers.is_empty(),
                )? {
                    HorizontalNavigation::Disclose {
                        expanded,
                        recursive,
                    } => {
                        self.disclose(state, cursor, Some(expanded), recursive);
                        None
                    }
                    HorizontalNavigation::Select(index) => Some(CollectionEvent::Activate {
                        index,
                        modifiers: Modifiers::empty(),
                        submitted: false,
                    }),
                }
            }
            CollectionEvent::DragRows(index) => Some(CollectionEvent::DragRows(remap(index)?)),
            CollectionEvent::ReorderStarted(index) => {
                Some(CollectionEvent::ReorderStarted(remap(index)?))
            }
            CollectionEvent::ReorderRowsFinished(before) => {
                let target = before.and_then(|index| {
                    if index == self.previous_count {
                        Some(self.tree.row_count())
                    } else {
                        remap(index)
                    }
                });
                Some(CollectionEvent::ReorderRowsFinished(target))
            }
            CollectionEvent::TableCellMenu { row, column } => {
                Some(CollectionEvent::TableCellMenu {
                    row: remap(row)?,
                    column,
                })
            }
            CollectionEvent::TableCell {
                ref mut row,
                ref mut input,
                ..
            } => {
                if matches!(input, crate::TableCellInput::EndDrag) {
                    return Some(event);
                }
                *row = remap(*row)?;
                if let crate::TableCellInput::Drag { from_row, .. } = input {
                    *from_row = remap(*from_row)?;
                }
                Some(event)
            }
            _ => Some(event),
        }
    }
}
