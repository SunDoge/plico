//! Fixed-height virtual rows on a retained scrolling viewport.

use std::{hash::Hash, ops::Range};

use crate::{
    ui::Ui,
    widgets::{box_, column, scroll},
};

/// Display a window of fixed-height rows from a larger collection.
///
/// The scroll extent always includes every row. Visible rows and a small
/// overscan band are declared with identities based on their indices.
#[track_caller]
#[rustfmt::skip]
pub fn virtual_list(
    ui: &mut Ui<'_>,
    count: usize,
    row_height: f32,
    viewport_height: f32,
    reveal: Option<usize>,
    render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    let scroll = scroll().reveal_item(reveal.filter(|&index| index < count), row_height.max(1.));
    virtual_rows(ui, scroll, count, row_height, viewport_height.max(row_height.max(1.)), |index| index, render_row);
}

/// Virtualize fixed-height rows by business identity and animate moves of retained rows.
/// Entering the overscan window mounts a row at rest. Ordinary scrolling only changes which
/// rows are declared and does not start a transition.
#[track_caller]
#[rustfmt::skip]
pub fn virtual_list_keyed<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    row_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    animation: plico::Animation,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    let row_height = row_height.max(1.);
    virtual_rows(
        ui,
        scroll(),
        count,
        row_height,
        viewport_height.max(row_height),
        row_key,
        |ui, index| {
            let target = index as f32 * row_height;
            let offset = ui.animate_to(target, animation) - target;
            column().size_full().translate(0., offset).show(ui, |ui| render_row(ui, index));
        },
    );
}

#[track_caller]
#[rustfmt::skip]
pub(super) fn virtual_rows<K: Hash>(
    ui: &mut Ui<'_>,
    scroll: super::Scroll,
    count: usize,
    row_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) -> crate::NodeId {
    const OVERSCAN: usize = 3;
    let row_height = row_height.max(1.);
    let window_rows = (viewport_height / row_height).ceil() as usize;
    scroll.width_full().height(viewport_height).show_virtual(ui, row_height, |ui, first_visible| {
        let first = first_visible.saturating_sub(OVERSCAN).min(count);
        let end = first.saturating_add(window_rows.saturating_add(OVERSCAN * 2)).min(count);
        if first != 0 {
            box_().width_full().height(first as f32 * row_height).show(ui);
        }
        for index in first..end {
            column().key(row_key(index)).width_full().height(row_height).show(ui, |ui| {
                render_row(ui, index);
            });
        }
        if end < count {
            box_().width_full().height((count - end) as f32 * row_height).show(ui);
        }
    })
}

/// Display a window of mixed-height rows measured as they become visible.
#[track_caller]
#[rustfmt::skip]
pub fn variable_virtual_list<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    estimated_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    variable_virtual_list_with_options(ui, count, estimated_height, viewport_height, row_key,
        VariableVirtualListOptions::default(), render_row);
}

/// Optional viewport changes and retention for a mixed-height list.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VariableVirtualListOptions {
    /// A row to bring into the viewport on this declaration. Takes priority over `scroll_by`.
    pub reveal: Option<usize>,
    /// Keep one offscreen row mounted, for example while it owns an active pointer gesture.
    pub keep_row: Option<usize>,
    /// Relative scroll offset in logical pixels.
    pub scroll_by: f32,
}

/// Display a mixed-height list, returning the scroll node and overscan range.
#[track_caller]
#[rustfmt::skip]
pub fn variable_virtual_list_with_options<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    estimated_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    options: VariableVirtualListOptions,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) -> (crate::NodeId, Range<usize>) {
    const OVERSCAN: usize = 3;
    let est = estimated_height.max(1.);
    let viewport = viewport_height.max(est);
    let window_rows = (viewport / est).ceil() as usize;
    let scroll = scroll().width_full().height(viewport);
    let scroll = if let Some(index) = options.reveal.filter(|&index| index < count) {
        scroll.reveal_item(Some(index), est)
    } else {
        scroll.scroll_by(options.scroll_by)
    };
    let mut rendered = 0..0;
    let node = scroll.show_virtual(ui, est, |ui, first_visible| {
        let first = first_visible.saturating_sub(OVERSCAN).min(count);
        let end = first.saturating_add(window_rows.saturating_add(OVERSCAN * 2)).min(count);
        let keep = options.keep_row.filter(|&index| index < count);
        let mut previous = 0;
        for index in keep.filter(|&index| index < first).into_iter().chain(first..end)
            .chain(keep.filter(|&index| index >= end))
        {
            if previous < index {
                box_().key(("unmounted range", previous)).width_full().height((index - previous) as f32 * est).show(ui);
            }
            column().key(row_key(index)).width_full().show(ui, |ui| {
                render_row(ui, index);
            });
            previous = index + 1;
        }
        if previous < count {
            box_().key(("unmounted range", previous)).width_full().height((count - previous) as f32 * est).show(ui);
        }
        rendered = first..end;
    });
    (node, rendered)
}
