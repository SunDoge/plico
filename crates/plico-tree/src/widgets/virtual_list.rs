//! Fixed- and mixed-height virtual rows on retained scrolling viewports.

mod each;
mod embedded;
pub use each::{Each, EachSource, each};
pub(crate) use embedded::EmbeddedRows;

use std::{hash::Hash, ops::Range};

use crate::{
    Key,
    ui::Ui,
    widgets::{box_, column, scroll},
};

use super::{VirtualListSnap, scroll::reconcile_virtual_snap};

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
    keep_row: Option<usize>,
}

impl RowWindow {
    pub(super) fn new(height: Option<f32>) -> Self {
        Self {
            height,
            overscan: 3,
            reuse: false,
            keep_row: None,
        }
    }

    fn indices(&self, range: Range<usize>, count: usize) -> impl Iterator<Item = usize> {
        let keep = self.keep_row.filter(|&i| i < count);
        keep.filter(|&i| i < range.start)
            .into_iter()
            .chain(range.clone())
            .chain(keep.filter(|&i| i >= range.end))
    }

    // Like NSH's culling window (nsh-core/core/cull.rs, 06b6d3b), retain
    // nearby rows on small moves and reversals. Reserve part of the overscan
    // for the next frame so a refill doesn't replace the entire band at once.
    fn retain(
        &self,
        ui: &mut Ui<'_>,
        range: Range<usize>,
        count: usize,
        fixed: Option<(f32, f32)>,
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
            .retain_window(start, end, fixed);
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
) -> (crate::NodeId, Range<usize>) {
    let row_height = row_height.max(1.);
    let scroll = window.scroll(scroll, row_height);
    let viewport_height = window.height;
    // A fractional offset can expose one more row before the next row boundary.
    let visible_rows = move |height: f32| {
        let rows = (height.max(row_height) / row_height).ceil() as usize;
        rows.saturating_add(usize::from(window.overscan == 0))
    };
    let fill_fallback = viewport_height.is_none().then(|| ui.viewport_size()[1]);
    let mut rendered = 0..0;
    let id = scroll.show_virtual(
        ui,
        row_height,
        fill_fallback,
        |ui, first_visible, allocated_height| {
            reconcile_virtual_snap(ui, count, &|row| Key::of(row_key(row)));
            let viewport = window.viewport(allocated_height, fill_fallback);
            let window_rows = visible_rows(viewport);
            let range = fixed_row_window(first_visible, window_rows, count, window.overscan);
            window.retain(ui, range.clone(), count, viewport_height.is_none().then_some((viewport, row_height)),
                |index| index as f32 * row_height);
            let mut previous = 0;
            for index in window.indices(range.clone(), count) {
                fixed_row_spacer(ui, index - previous, row_height);
                previous = index + 1;
                column().key(row_key(index)).width_full().height(row_height).show(ui, |ui| {
                    render_row(ui, index);
                });
            }
            fixed_row_spacer(ui, count - previous, row_height);
            rendered = range;
        },
    );
    (id, rendered)
}

/// Optional viewport changes and retention for a mixed-height list.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct RowOptions<'a> {
    estimate: f32,
    estimates: &'a [(usize, f32)],
    /// A row to bring into the viewport on this declaration. Takes priority over `scroll_by`.
    reveal: Option<usize>,
    /// If present, reveal this interval from the top of the revealed row after layout.
    reveal_region: Option<[f32; 2]>,
    /// Bump when the same index can refer to different content or layout.
    generation: u64,
    /// Forward cross-axis wheel movement to the owner of the list.
    track_cross_scroll: bool,
    /// Relative scroll offset in logical pixels.
    scroll_by: f32,
    /// Snap to all rows or a sparse set of selected targets.
    snap: VirtualListSnap<'a>,
}

#[rustfmt::skip]
fn variable_rows<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    mut window: RowWindow,
    row_key: impl Fn(usize) -> K,
    options: RowOptions<'_>,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) -> (crate::NodeId, Range<usize>) {
    let est = options.estimate;
    let target = options.reveal.filter(|&index| index < count);
    let scroll = window.scroll(scroll(), est).track_cross_scroll(options.track_cross_scroll)
        .virtual_snap(count, None, options.snap);
    let fill = window.height.is_none().then(|| ui.viewport_size()[1]);
    window.keep_row = window.keep_row.or(target);
    let mut rendered = 0..0;
    let node = scroll.show_variable(
        ui,
        count,
        est,
        options.generation,
        fill,
        |ui, heights, offset, allocated, measured| {
            heights.seed(options.estimates);
            let viewport = window.viewport(allocated, fill).max(est);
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
            window.retain(ui, first..end, count, None, |index| {
                heights.top(index) as f32
            });
            let mut previous = 0;
            measured.reserve(end.saturating_sub(first) + 1);
            for index in window.indices(first..end, count) {
                if previous < index {
                    let height = (heights.top(index) - heights.top(previous)) as f32;
                    box_().key(("unmounted range", previous)).width_full().height(height).show(ui);
                }
                let (node, _) = column().key(row_key(index)).width_full().show_id(ui, |ui| {
                    render_row(ui, index);
                });
                // A one-shot request can precede both the first viewport allocation
                // and measurement of the target row (including its section header).
                if target == Some(index) {
                    if let Some(vertical) = options.reveal_region {
                        ui.reveal_in_scroll_region(node, vertical);
                    } else {
                        ui.reveal_in_scroll(node);
                    }
                }
                measured.push((index, node));
                previous = index + 1;
            }
            if previous < count {
                let height = (heights.top(count) - heights.top(previous)) as f32;
                box_().key(("unmounted range", previous)).width_full().height(height).show(ui);
            }
            rendered = first..end;
        },
    );
    (node, rendered)
}
