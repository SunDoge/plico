use std::hash::Hash;

use super::{RowWindow, VariableVirtualListOptions, scroll, variable_rows, virtual_rows};
use crate::{NodeId, Ui};

/// A virtual scrolling viewport over a borrowed slice. See [each].
pub struct Each<'a, T, F = fn(usize) -> usize> {
    items: &'a [T],
    row_key: F,
    window: RowWindow,
    item_height: Option<f32>,
    generation: u64,
}

/// Declare only visible items and overscan. Inside a vertical scroll, rows
/// flow with surrounding content and share its viewport. Outside one, the
/// list fills its parent. [Each::height] always creates a separate scroll.
///
/// Rows are measured on demand by default. Use [Each::item_height] for uniform
/// rows. Indices identify rows unless [Each::key] supplies a stable identity.
///
/// ```
/// use plico_tree::prelude::*;
/// #[component]
/// fn builds(ui: &mut Ui<'_>, names: &[String]) {
///     each(names).key(|name| name.as_str()).item_height(32.).show(ui, |ui, name| {
///         text(name.as_str()).show(ui);
///     });
/// }
/// ```
pub fn each<T>(items: &[T]) -> Each<'_, T> {
    Each {
        items,
        row_key: std::convert::identity,
        window: RowWindow {
            reuse: true,
            ..RowWindow::new(None)
        },
        item_height: None,
        generation: 0,
    }
}

impl<'a, T, F> Each<'a, T, F> {
    /// Use a unique business key so mounted rows retain their state across moves.
    pub fn key<K: Hash>(self, key: impl Fn(&'a T) -> K) -> Each<'a, T, impl Fn(usize) -> K> {
        let items = self.items;
        Each {
            items,
            row_key: move |index| key(&items[index]),
            window: self.window,
            item_height: self.item_height,
            generation: self.generation,
        }
    }

    /// Skip measurement and allocate exactly this height to each row.
    pub fn item_height(mut self, height: f32) -> Self {
        self.item_height = Some(height.max(1.));
        self
    }

    /// Use an independent scroll viewport of this height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.window.height = Some(height);
        self
    }

    /// Extra rows on either side of the visible range (default 3).
    pub fn overscan(mut self, rows: usize) -> Self {
        self.window.overscan = rows;
        self
    }

    /// Change this when reordering or editing mixed-height rows to invalidate
    /// the height estimates cached by index. Fixed-height rows ignore it.
    pub fn generation(mut self, generation: u64) -> Self {
        self.generation = generation;
        self
    }
}

impl<'a, T, K: Hash, F: Fn(usize) -> K> Each<'a, T, F> {
    /// Return the row group node, or the viewport node for a standalone list.
    pub fn show(self, ui: &mut Ui<'_>, mut row: impl FnMut(&mut Ui<'_>, &'a T)) -> NodeId {
        let count = self.items.len();
        let render = |ui: &mut Ui<'_>, index: usize| row(ui, &self.items[index]);
        if self.window.height.is_none() && super::embedded::in_scroll(ui) {
            return super::embedded::show(
                ui,
                count,
                self.item_height,
                self.window.overscan,
                self.generation,
                self.row_key,
                render,
            );
        }
        if let Some(height) = self.item_height {
            virtual_rows(
                ui,
                scroll(),
                count,
                height,
                self.window,
                self.row_key,
                render,
            )
        } else {
            let options = VariableVirtualListOptions {
                generation: self.generation,
                ..Default::default()
            };
            variable_rows(ui, count, 32., self.window, self.row_key, options, render).0
        }
    }
}
