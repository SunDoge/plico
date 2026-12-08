//! Application-owned column preferences and selection for virtual tables.
use crate::{Justify, Key};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableCellRange {
    pub anchor: Option<&'static str>,
    pub cursor: Option<&'static str>,
    pub all: bool,
}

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

/// Selection, sort order and geometry are owned by the application.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableState {
    pub selected: Option<Key>,
    pub selection: Option<HashSet<Key>>,
    pub cells: TableCellRange,
    pub sort: Vec<TableSort>,
    pub columns: TableLayout,
}
