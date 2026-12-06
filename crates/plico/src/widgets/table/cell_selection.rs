//! Cell selection follows MyGO ui/cellselect.go at the revision in table.rs.
use super::*;

/// Optional spreadsheet tints. Omitted cell colors follow the active theme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TableCellsStyle {
    pub cell: Option<Color>,
    pub cell_text: Option<Color>,
    /// Background behind selected cells in a selected row, with its alpha.
    pub row: Option<(Color, f32)>,
    /// Background of unselected odd-indexed rows, with its alpha.
    pub stripe: Option<(Color, f32)>,
}

/// Column IDs rather than slots keep the range attached to reordered columns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableCellRange {
    pub anchor: Option<&'static str>,
    pub cursor: Option<&'static str>,
    pub all: bool,
}

impl TableCellRange {
    fn repair(&mut self, order: &[TableColumnSpec<'_>]) {
        let data = |id| {
            order
                .iter()
                .any(|col| !col.row_header && Some(col.id) == id)
        };
        if !data(self.cursor) {
            self.cursor = order.iter().find(|col| !col.row_header).map(|col| col.id);
        }
        if !data(self.anchor) {
            self.anchor = self.cursor;
        }
    }

    pub(super) fn indices(self, order: &[TableColumnSpec<'_>]) -> Range<usize> {
        if self.all {
            return 0..order.len();
        }
        let index = |id| order.iter().position(|col| Some(col.id) == id);
        if let (Some(a), Some(b)) = (index(self.anchor), index(self.cursor)) {
            a.min(b)..a.max(b) + 1
        } else {
            0..0
        }
    }
}

impl TableState {
    /// IDs of the selected data columns in the current display order.
    pub fn selected_columns(&self, columns: &[TableColumnSpec<'_>]) -> Vec<&'static str> {
        let order = self.displayed_columns(columns);
        order[self.cells.indices(&order)]
            .iter()
            .filter(|column| !column.row_header)
            .map(|column| column.id)
            .collect()
    }

    /// Choose a column interval for the supplied row keys.
    /// Returns whether the selection changed.
    pub fn select_columns(
        &mut self,
        columns: &[TableColumnSpec<'_>],
        from: &'static str,
        to: &'static str,
        rows: impl IntoIterator<Item = Key>,
    ) -> bool {
        let exists = |id| {
            columns
                .iter()
                .any(|column| column.id == id && !column.row_header)
        };
        let Some(selection) = &mut self.selection else {
            return false;
        };
        if !exists(from) || !exists(to) {
            return false;
        }
        let next = rows.into_iter().collect();
        let cells = TableCellRange {
            anchor: Some(from),
            cursor: Some(to),
            all: false,
        };
        let changed = *selection != next || self.cells != cells;
        *selection = next;
        self.cells = cells;
        changed
    }

    pub(super) fn displayed_columns<'columns, 'title>(
        &self,
        columns: &'columns [TableColumnSpec<'title>],
    ) -> Cow<'columns, [TableColumnSpec<'title>]> {
        if self.columns.order.is_empty() {
            Cow::Borrowed(columns)
        } else {
            Cow::Owned(
                self.columns
                    .column_order(columns)
                    .map(|index| columns[index])
                    .collect(),
            )
        }
    }

    pub(super) fn repair_cells(&mut self, order: &[TableColumnSpec<'_>]) {
        self.cells.repair(order);
    }

    pub(super) fn choose_all_cells(
        &mut self,
        count: usize,
        key: &impl Fn(usize) -> Option<Key>,
    ) -> bool {
        let before = self.cells;
        self.cells.all = true;
        let mut changed = before != self.cells;
        if let Some(selection) = &mut self.selection {
            let selected: HashSet<_> = (0..count).filter_map(key).collect();
            changed |= *selection != selected;
            *selection = selected;
        }
        changed
    }

    pub(super) fn input_cell(
        &mut self,
        row: usize,
        input: crate::TableCellInput,
        column: u64,
        order: &[TableColumnSpec<'_>],
        key: &impl Fn(usize) -> Option<Key>,
        response: &mut TableResponse,
    ) {
        use crate::TableCellInput::*;
        let before = self.cells;
        let find = |id| order.iter().position(|col| column_key(col.id) == id);
        let Some(index) = find(column) else {
            return;
        };
        let spec = order[index];
        match input {
            Select { modifiers } => {
                response.selection_changed |= self.choose(key, row, modifiers);
                if spec.row_header {
                    self.cells.all = true;
                } else if modifiers.shift() {
                    self.cells.cursor = Some(spec.id);
                    self.cells.all = false;
                } else if !modifiers.primary_shortcut() {
                    self.cells = TableCellRange {
                        anchor: Some(spec.id),
                        cursor: Some(spec.id),
                        all: false,
                    };
                }
            }
            Submit => response.submitted = key(row),
            Drag {
                from_row,
                from_column,
                modifiers,
            } => {
                let Some(from) = find(from_column) else {
                    return;
                };
                let anchor = if modifiers.shift() {
                    self.pivot.or(self.cursor).unwrap_or(from_row)
                } else {
                    from_row
                };
                let base = self.cell_drag.get_or_insert_with(|| CellDrag {
                    from_column,
                    base: self
                        .selection
                        .as_ref()
                        .filter(|_| modifiers.primary_shortcut())
                        .cloned()
                        .unwrap_or_default(),
                });
                let mut next = base.base.clone();
                next.extend((anchor.min(row)..=anchor.max(row)).filter_map(key));
                if let Some(selection) = &mut self.selection {
                    response.selection_changed |= *selection != next;
                    *selection = next;
                }
                self.cursor = Some(row);
                self.pivot = Some(anchor);
                self.pivot_key = key(anchor);
                self.span = RowSpan::between(anchor, row);
                self.selected = key(row);
                if order[from].row_header {
                    self.cells.all = true;
                } else {
                    let anchor_column = if modifiers.shift() {
                        self.cells.anchor.unwrap_or(order[from].id)
                    } else {
                        order[from].id
                    };
                    let target = if spec.row_header && index < from {
                        order[index..=from].iter().find(|col| !col.row_header)
                    } else if spec.row_header {
                        order[from..=index].iter().rev().find(|col| !col.row_header)
                    } else {
                        Some(&spec)
                    };
                    self.cells = TableCellRange {
                        anchor: Some(anchor_column),
                        cursor: target.map(|col| col.id),
                        all: false,
                    };
                }
            }
            EndDrag => self.cell_drag = None,
        }
        response.selection_changed |= self.cells != before;
    }

    pub(super) fn move_cell(
        &mut self,
        order: &[TableColumnSpec<'_>],
        direction: Direction,
        KeyboardCellMove { key, extend }: KeyboardCellMove<'_>,
        row_key: &impl Fn(usize) -> Option<Key>,
        response: &mut TableResponse,
    ) {
        let forward = (key == "ArrowRight") != (direction == Direction::Rtl);
        let before = self.cells;
        if let Some(at) = order
            .iter()
            .position(|col| Some(col.id) == self.cells.cursor)
        {
            let next = if forward {
                order[at + 1..].iter().find(|col| !col.row_header)
            } else {
                order[..at].iter().rev().find(|col| !col.row_header)
            };
            if let Some(next) = next {
                self.cells.cursor = Some(next.id);
            }
        }
        if !extend {
            self.cells.anchor = self.cells.cursor;
            self.cells.all = false;
            if let Some(row) = self.cursor {
                response.selection_changed |= self.choose(row_key, row, Modifiers::empty());
            }
        }
        response.selection_changed |= self.cells != before;
    }
}

#[derive(Clone, Debug)]
pub(super) struct CellDrag {
    pub(super) from_column: u64,
    base: HashSet<Key>,
}

pub(super) struct KeyboardCellMove<'a> {
    pub(super) key: &'a str,
    pub(super) extend: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_range_pivot_follows_its_key_and_restarts_if_removed() {
        let mut state = TableState {
            selection: Some(HashSet::new()),
            ..Default::default()
        };
        let keys = |rows: &'static [u64]| move |i: usize| rows.get(i).copied().map(Key::from);
        let before = keys(&[10, 20, 30, 40, 50]);
        state.choose(&before, 1, Modifiers::empty());
        state.choose(&before, 3, Modifiers::SHIFT);
        let reordered = keys(&[50, 30, 40, 10, 20]);
        state.sync_cursor(5, reordered);
        state.choose(&reordered, 3, Modifiers::SHIFT);
        assert_eq!(state.pivot, Some(4));
        assert!(
            state
                .selection
                .as_ref()
                .unwrap()
                .contains(&Key::from(20_u64))
        );
        let removed = keys(&[50, 30, 40, 10]);
        state.sync_cursor(4, removed);
        state.choose(&removed, 1, Modifiers::SHIFT);
        assert_eq!(state.selection, Some(HashSet::from([Key::from(30_u64)])));
        assert_eq!(state.pivot, Some(1));
    }
}
