//! Column definitions and row selection for retained tables.
use crate::Key;
use std::collections::HashSet;

/// A display column in a retained table.
#[derive(Clone, Copy, Debug)]
pub struct TableColumnSpec<'a> {
    pub title: &'a str,
    /// Zero shares the space left by fixed-width columns.
    pub width: f32,
}

impl<'a> TableColumnSpec<'a> {
    pub const fn new(title: &'a str) -> Self {
        Self { title, width: 0. }
    }

    pub const fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

/// Row selection uses application keys so it survives changes in display order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableState {
    pub selected: Option<Key>,
    pub selection: Option<HashSet<Key>>,
}
