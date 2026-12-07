//! Fixed- and mixed-height virtual rows on retained scrolling viewports.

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
    /// If present, reveal this interval from the top of the revealed row after layout.
    pub reveal_region: Option<[f32; 2]>,
    /// Bump when the same index can refer to different content or layout.
    pub generation: u64,
    /// Forward cross-axis wheel movement to the owner of the list.
    pub track_cross_scroll: bool,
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
    let target = options.reveal.filter(|&index| index < count);
    let scroll = scroll().width_full().height(viewport).track_cross_scroll(options.track_cross_scroll);
    let mut rendered = 0..0;
    let node = scroll.show_variable(ui, count, est, options.generation, |ui, heights, offset| {
        let requested = if let Some(row) = target {
            let start = heights.top(row) as f32;
            let limits = options.reveal_region.map(|[a, b]| [start + a, start + b])
                .unwrap_or([start, heights.top(row + 1) as f32]);
            if limits[0] < offset { limits[0] } else { offset.max(limits[1] - viewport) }
        } else {
            offset + options.scroll_by
        }.clamp(0., (heights.top(count) as f32 - viewport).max(0.));
        if (requested - offset).abs() > 0.01 {
            ui.scroll_content_to(requested);
        }
        let first = heights.row_at(f64::from(requested)).saturating_sub(OVERSCAN).min(count);
        let end = heights.row_at(f64::from(requested + viewport)).saturating_add(1 + OVERSCAN).min(count);
        let keep = options.keep_row.or(target).filter(|&index| index < count);
        let mut previous = 0;
        let mut measured = Vec::with_capacity(end.saturating_sub(first) + 1);
        for index in keep.filter(|&index| index < first).into_iter().chain(first..end)
            .chain(keep.filter(|&index| index >= end))
        {
            if previous < index {
                let height = (heights.top(index) - heights.top(previous)) as f32;
                box_().key(("unmounted range", previous)).width_full().height(height).show(ui);
            }
            let (node, _) = column().key(row_key(index)).width_full().show_id(ui, |ui| {
                render_row(ui, index);
            });
            if target == Some(index)
                && let Some(vertical) = options.reveal_region
            {
                ui.reveal_in_scroll_region(node, vertical);
            }
            measured.push((index, node));
            previous = index + 1;
        }
        if previous < count {
            let height = (heights.top(count) - heights.top(previous)) as f32;
            box_().key(("unmounted range", previous)).width_full().height(height).show(ui);
        }
        rendered = first..end;
        measured
    });
    (node, rendered)
}
