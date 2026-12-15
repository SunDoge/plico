//! Fixed- and mixed-height virtual rows on retained scrolling viewports.

mod each;
mod embedded;
pub use each::{Each, each};
pub(crate) use embedded::EmbeddedRows;

use std::{hash::Hash, ops::Range};

use crate::{
    Key,
    ui::Ui,
    widgets::{box_, column, scroll},
};

use super::{VirtualListSnap, scroll::reconcile_virtual_snap};

/// Display a window of fixed-height rows from a larger collection.
///
/// The scroll extent always includes every row. Visible rows and a small
/// overscan band are declared with identities based on their indices.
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
    virtual_rows(ui, scroll, count, row_height, RowWindow::new(Some(viewport_height)), |index| index, render_row);
}

/// Display fixed-height virtual rows in the height allocated by the parent.
/// Layout updates the mounted row window when that allocation changes.
/// An unbounded parent uses the window viewport as the fallback height.
#[rustfmt::skip]
pub fn virtual_list_fill(
    ui: &mut Ui<'_>,
    count: usize,
    row_height: f32,
    reveal: Option<usize>,
    render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    let scroll = scroll().reveal_item(reveal.filter(|&index| index < count), row_height.max(1.));
    virtual_rows(ui, scroll, count, row_height, RowWindow::new(None), |index| index, render_row);
}

/// Display fixed-height virtual rows with snapping and stable row identities.
#[rustfmt::skip]
pub fn virtual_list_with_snap<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    row_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    snap: VirtualListSnap<'_>,
    render_row: impl FnMut(&mut Ui<'_>, usize),
) -> crate::NodeId {
    let row_height = row_height.max(1.);
    let scroll = scroll().virtual_snap(count, Some(row_height), snap);
    virtual_rows(ui, scroll, count, row_height, RowWindow::new(Some(viewport_height)), row_key, render_row)
}

/// Virtualize fixed-height rows by business identity and animate moves of retained rows.
/// Entering the overscan window mounts a row at rest. Ordinary scrolling only changes which
/// rows are declared and does not start a transition.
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
        RowWindow::new(Some(viewport_height)),
        row_key,
        |ui, index| {
            let target = index as f32 * row_height;
            let offset = ui.animate_to(target, animation) - target;
            column().size_full().translate(0., offset).show(ui, |ui| render_row(ui, index));
        },
    );
}

pub(super) fn fixed_row_window(
    first_visible: usize,
    visible_rows: usize,
    count: usize,
    overscan: usize,
) -> Range<usize> {
    let first = first_visible.saturating_sub(overscan).min(count);
    let end = first
        .saturating_add(visible_rows.saturating_add(overscan.saturating_mul(2)))
        .min(count);
    first..end
}

pub(super) fn fixed_row_spacer(ui: &mut Ui<'_>, rows: usize, row_height: f32) {
    if rows != 0 {
        box_()
            .width_full()
            .height(rows as f32 * row_height)
            .show(ui);
    }
}

pub(super) struct RowWindow {
    height: Option<f32>,
    overscan: usize,
    reuse: bool,
}

impl RowWindow {
    pub(super) fn new(height: Option<f32>) -> Self {
        Self {
            height,
            overscan: 3,
            reuse: false,
        }
    }

    // Like NSH's culling window (nsh-core/core/cull.rs, 06b6d3b), retain
    // nearby rows on small moves and reversals. Reserve part of the overscan
    // for the next frame so a refill doesn't replace the entire band at once.
    fn retain(
        &self,
        ui: &mut Ui<'_>,
        range: Range<usize>,
        count: usize,
        mut top: impl FnMut(usize) -> f32,
    ) {
        if !self.reuse {
            return;
        }
        let margin = self.overscan.min(range.len() / 2) / 2;
        let start = if range.start == 0 {
            0.
        } else {
            top(range.start + margin)
        };
        let end = if range.end == count {
            f32::INFINITY
        } else {
            top(range.end - margin)
        };
        ui.current_widget_mut::<super::ScrollWidget>()
            .expect("mounted scroll")
            .retain_window(start, end);
    }

    fn viewport(&self, allocated: f32, fallback: Option<f32>) -> f32 {
        self.height.unwrap_or_else(|| {
            if self.reuse && allocated <= 0. {
                fallback.unwrap_or(allocated)
            } else {
                allocated
            }
        })
    }

    fn scroll(&self, scroll: super::Scroll, minimum: f32) -> super::Scroll {
        let scroll = scroll.width_full();
        if let Some(height) = self.height {
            scroll.height(height.max(minimum))
        } else {
            scroll.height_full().grow(1.).min_height(0.)
        }
    }
}

#[rustfmt::skip]
pub(super) fn virtual_rows<K: Hash>(
    ui: &mut Ui<'_>,
    scroll: super::Scroll,
    count: usize,
    row_height: f32,
    window: RowWindow,
    row_key: impl Fn(usize) -> K,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) -> crate::NodeId {
    let row_height = row_height.max(1.);
    let scroll = window.scroll(scroll, row_height);
    let viewport_height = window.height;
    // A fractional offset can expose one more row before the next row boundary.
    let visible_rows = move |height: f32| {
        let rows = (height.max(row_height) / row_height).ceil() as usize;
        rows.saturating_add(usize::from(window.overscan == 0))
    };
    let fill_fallback = viewport_height.is_none().then(|| ui.viewport_size()[1]);
    let mut window_rows = 0;
    let id = scroll.show_virtual(
        ui,
        row_height,
        fill_fallback,
        |ui, first_visible, allocated_height| {
            reconcile_virtual_snap(ui, count, &|row| Key::of(row_key(row)));
            let viewport = window.viewport(allocated_height, fill_fallback);
            window_rows = visible_rows(viewport);
            let range = fixed_row_window(first_visible, window_rows, count, window.overscan);
            window.retain(ui, range.clone(), count, |index| index as f32 * row_height);
            fixed_row_spacer(ui, range.start, row_height);
            for index in range.clone() {
                column().key(row_key(index)).width_full().height(row_height).show(ui, |ui| {
                    render_row(ui, index);
                });
            }
            fixed_row_spacer(ui, count - range.end, row_height);
        },
    );
    if viewport_height.is_none() && !window.reuse {
        ui.tree.layout_observers.push(Box::new(move |tree| {
            tree.get_pod(id).is_some_and(|pod| visible_rows(pod.size.height) != window_rows)
        }));
    }
    id
}

/// Display a window of mixed-height rows measured as they become visible.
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
pub struct VariableVirtualListOptions<'a> {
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
    /// Snap to all rows or a sparse set of selected targets.
    pub snap: VirtualListSnap<'a>,
}

/// Display a mixed-height list, returning the scroll node and overscan range.
#[rustfmt::skip]
pub fn variable_virtual_list_with_options<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    estimated_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    options: VariableVirtualListOptions<'_>,
    render_row: impl FnMut(&mut Ui<'_>, usize),
) -> (crate::NodeId, Range<usize>) {
    variable_rows(ui, count, estimated_height, RowWindow::new(Some(viewport_height)), row_key, options, render_row)
}

#[rustfmt::skip]
fn variable_rows<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    estimated_height: f32,
    window: RowWindow,
    row_key: impl Fn(usize) -> K,
    options: VariableVirtualListOptions<'_>,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) -> (crate::NodeId, Range<usize>) {
    let est = estimated_height.max(1.);
    let target = options.reveal.filter(|&index| index < count);
    let scroll = window.scroll(scroll(), est).track_cross_scroll(options.track_cross_scroll)
        .virtual_snap(count, None, options.snap);
    let fill = window.height.is_none().then(|| ui.viewport_size()[1]);
    let mut viewport = 0.;
    let mut rendered = 0..0;
    let node = scroll.show_variable(
        ui,
        count,
        est,
        options.generation,
        fill,
        |ui, heights, offset, allocated| {
            viewport = window.viewport(allocated, fill).max(est);
            reconcile_virtual_snap(ui, count, &|row| Key::of(row_key(row)));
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
            let first = heights.row_at(f64::from(requested)).saturating_sub(window.overscan).min(count);
            let end = heights.row_at(f64::from(requested + viewport)).saturating_add(window.overscan.saturating_add(1))
                .min(count);
            window.retain(ui, first..end, count, |index| heights.top(index) as f32);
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
        },
    );
    if fill.is_some() && !window.reuse {
        ui.tree.layout_observers.push(Box::new(move |tree| {
            tree.get_pod(node).is_some_and(|pod| pod.size.height.max(est) != viewport)
        }));
    }
    (node, rendered)
}
