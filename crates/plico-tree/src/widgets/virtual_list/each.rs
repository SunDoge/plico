use std::{hash::Hash, ops::Range};

use super::{RowOptions, RowWindow, scroll, variable_rows, virtual_rows};
use crate::{
    NodeId, Ui,
    widgets::{VirtualListSnap, column},
};

/// Random access lets a list seek directly to the first visible row.
pub trait EachSource {
    type Item;
    fn count(&self) -> usize;
    fn item(&self, index: usize) -> Self::Item;
}

impl EachSource for Range<usize> {
    type Item = usize;
    fn count(&self) -> usize {
        self.len()
    }
    fn item(&self, index: usize) -> usize {
        self.start + index
    }
}

impl<'a, T> EachSource for &'a [T] {
    type Item = &'a T;
    fn count(&self) -> usize {
        self.len()
    }
    fn item(&self, index: usize) -> &'a T {
        &self[index]
    }
}

impl<'a, T> EachSource for &'a Vec<T> {
    type Item = &'a T;
    fn count(&self) -> usize {
        self.len()
    }
    fn item(&self, index: usize) -> &'a T {
        &self[index]
    }
}

impl<'a, T, const N: usize> EachSource for &'a [T; N] {
    type Item = &'a T;
    fn count(&self) -> usize {
        N
    }
    fn item(&self, index: usize) -> &'a T {
        &self[index]
    }
}

// Only animate_moves binds the animation engine. Keep the dispatch on the stack.
type DrawMovingRow = fn(&mut Ui<'_>, f32, plico::Animation, &mut dyn FnMut(&mut Ui<'_>));

struct RowMotion {
    animation: plico::Animation,
    draw: DrawMovingRow,
}

fn draw_moving_row(
    ui: &mut Ui<'_>,
    target: f32,
    animation: plico::Animation,
    row: &mut dyn FnMut(&mut Ui<'_>),
) {
    let offset = ui.animate_to(target, animation) - target;
    column().size_full().translate(0., offset).show(ui, row);
}

/// Virtual rows from a borrowed collection or a range. See [each].
pub struct Each<'a, S, F> {
    items: S,
    row_key: F,
    window: RowWindow,
    item_height: Option<f32>,
    options: RowOptions<'a>,
    animation: Option<RowMotion>,
    standalone: bool,
}

/// Declare only visible items and overscan. Inside a vertical scroll, rows
/// share its viewport unless a height or independent scroll controls are set.
/// Outside one, the list fills its parent. Indices are zero-based within the source.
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
pub fn each<'a, S: EachSource>(items: S) -> Each<'a, S, impl Fn(&S, usize) -> usize> {
    Each {
        items,
        row_key: |_: &S, i| i,
        window: RowWindow {
            reuse: true,
            ..RowWindow::new(None)
        },
        item_height: None,
        options: RowOptions {
            estimate: 32.,
            ..Default::default()
        },
        animation: None,
        standalone: false,
    }
}

impl<'a, S: EachSource, F> Each<'a, S, F> {
    /// Use a unique business key so mounted rows retain their state across moves.
    pub fn key<K: Hash>(self, key: impl Fn(S::Item) -> K) -> Each<'a, S, impl Fn(&S, usize) -> K> {
        Each {
            items: self.items,
            row_key: move |source: &S, index| key(source.item(index)),
            window: self.window,
            item_height: self.item_height,
            options: self.options,
            animation: self.animation,
            standalone: self.standalone,
        }
    }

    /// Skip measurement and allocate exactly this height to each row.
    pub fn item_height(mut self, height: f32) -> Self {
        self.item_height = Some(height.max(1.));
        self
    }

    /// Measure rows on demand, using this estimate for unseen rows (default 32).
    pub fn estimated_item_height(mut self, height: f32) -> Self {
        self.item_height = None;
        self.options.estimate = height.max(1.);
        self
    }

    /// Override the estimate for sparse mixed-height rows such as group headers.
    /// Actual measurements win. Change `generation` when the estimates change.
    pub fn item_height_hints(mut self, hints: &'a [(usize, f32)]) -> Self {
        self.options.estimates = hints;
        self
    }

    plico::builder_setters! {
        /// Use an independent scroll viewport of this height in logical pixels.
        height(height: f32) => window.height = Some(height);
        /// Extra rows on either side of the visible range (default 3).
        overscan(rows: usize) => window.overscan = rows;
        /// Invalidate measurements after reordering or editing mixed-height rows.
        generation(generation: u64) => options.generation = generation;
        /// Bring a row into view on this declaration. Out-of-range indices are ignored.
        reveal(index: Option<usize>) => options.reveal = index;
        /// Limit the reveal request to an interval relative to the row's top.
        reveal_region(region: Option<[f32; 2]>) => options.reveal_region = region;
        /// Fill the parent as a separate scroll viewport even inside another scroll.
        standalone() => standalone = true;
    }

    /// Snap the independent viewport to row boundaries or selected targets.
    pub fn snap(mut self, snap: VirtualListSnap<'a>) -> Self {
        self.standalone = true;
        self.options.snap = snap;
        self
    }

    /// Animate changes of index for retained fixed-height rows.
    pub fn animate_moves(mut self, animation: plico::Animation) -> Self {
        self.animation = Some(RowMotion {
            animation,
            draw: draw_moving_row,
        });
        self
    }

    /// Keep a row mounted during a gesture in an independent viewport.
    pub fn keep_row(mut self, index: Option<usize>) -> Self {
        self.standalone = true;
        self.window.keep_row = index;
        self
    }

    /// Move an independent viewport by a relative offset unless revealing a row.
    pub fn scroll_by(mut self, delta: f32) -> Self {
        self.standalone = true;
        self.options.scroll_by = delta;
        self
    }

    /// Forward horizontal wheel movement to the independent list's owner.
    pub fn track_cross_scroll(mut self, track: bool) -> Self {
        self.standalone = true;
        self.options.track_cross_scroll = track;
        self
    }
}

impl<S: EachSource, K: Hash, F: Fn(&S, usize) -> K> Each<'_, S, F> {
    /// Return the row group node, or the viewport node for a standalone list.
    pub fn show(self, ui: &mut Ui<'_>, mut row: impl FnMut(&mut Ui<'_>, S::Item)) -> NodeId {
        self.show_indexed(ui, |ui, _, item| row(ui, item))
    }

    /// Pass the zero-based index alongside the item, e.g. for section headers.
    pub fn show_indexed(
        self,
        ui: &mut Ui<'_>,
        row: impl FnMut(&mut Ui<'_>, usize, S::Item),
    ) -> NodeId {
        self.mount(ui, row).0
    }

    /// Return the mounted window including overscan, excluding any pinned outlier.
    pub fn show_with_range(
        self,
        ui: &mut Ui<'_>,
        mut row: impl FnMut(&mut Ui<'_>, S::Item),
    ) -> (NodeId, Range<usize>) {
        self.mount(ui, |ui, _, item| row(ui, item))
    }

    fn mount(
        self,
        ui: &mut Ui<'_>,
        mut row: impl FnMut(&mut Ui<'_>, usize, S::Item),
    ) -> (NodeId, Range<usize>) {
        let count = self.items.count();
        let key = &|i| crate::Key::of((self.row_key)(&self.items, i));
        let render = &mut |ui: &mut Ui<'_>, i: usize| {
            let mut draw = |ui: &mut Ui<'_>| row(ui, i, self.items.item(i));
            if let (Some(height), Some(motion)) = (self.item_height, &self.animation) {
                (motion.draw)(ui, i as f32 * height, motion.animation, &mut draw);
            } else {
                draw(ui);
            }
        };
        let opts = self.options;
        if !self.standalone && self.window.height.is_none() && super::embedded::in_scroll(ui) {
            return super::embedded::show(
                ui,
                count,
                self.item_height,
                self.window.overscan,
                opts,
                key,
                render,
            );
        }
        if let Some(height) = self.item_height {
            let scroll = scroll()
                .track_cross_scroll(opts.track_cross_scroll)
                .virtual_snap(count, Some(height), opts.snap);
            let scroll = if let Some(index) = opts.reveal.filter(|&i| i < count) {
                let top = index as f32 * height;
                let [a, b] = opts.reveal_region.unwrap_or([0., height]);
                scroll.reveal_range(Some((top + a, top + b)))
            } else {
                scroll.scroll_by(opts.scroll_by)
            };
            virtual_rows(ui, scroll, count, height, self.window, key, render)
        } else {
            variable_rows(ui, count, self.window, key, opts, render)
        }
    }
}
