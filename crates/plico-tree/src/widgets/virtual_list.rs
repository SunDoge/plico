//! Fixed- and mixed-height virtual rows on retained scrolling viewports.

mod each;
mod embedded;
pub use each::{Each, EachSource, each};
pub(crate) use embedded::EmbeddedRows;

use std::ops::Range;

use crate::{
    FULL,
    ui::Ui,
    widgets::{box_, column, scroll},
};

use super::{VirtualListSnap, scroll::reconcile_virtual_snap};

#[rustfmt::skip]
pub(super) fn fixed_row_spacer(ui: &mut Ui<'_>, rows: usize, row_height: f32) {
    if rows != 0 {
        box_().size(FULL, rows as f32 * row_height).show(ui);
    }
}

#[derive(plico::Defaults)]
pub(super) struct RowWindow<'a> {
    standalone: bool,
    item_height: Option<f32>,
    height: Option<f32>,
    #[initial(3)]
    overscan: usize,
    reuse: bool,
    keep_row: Option<usize>,
    #[initial(32.)]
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

impl RowWindow<'_> {
    pub(super) fn new(height: Option<f32>) -> Self {
        Self {
            height,
            ..Default::default()
        }
    }

    pub(super) fn overscanned(height: f32, overscan: usize) -> Self {
        Self {
            overscan,
            reuse: true,
            ..Self::new(Some(height))
        }
    }

    // Fixed rows keep a full overscan band even at the top. Measured rows
    // (including inline lists) pad the actual visible range at both ends.
    fn start(&self, first: usize, count: usize) -> usize {
        first.saturating_sub(self.overscan).min(count)
    }

    fn measured_range(&self, first: usize, last: usize, count: usize) -> Range<usize> {
        self.start(first, count)
            ..last
                .saturating_add(1)
                .saturating_add(self.overscan)
                .min(count)
    }

    fn region(&self, start: f32, end: f32) -> [f32; 2] {
        self.reveal_region
            .map_or([start, end], |[a, b]| [start + a, start + b])
    }

    fn show(
        self,
        ui: &mut Ui<'_>,
        count: usize,
        key: &dyn Fn(usize) -> crate::Key,
        render: &mut dyn FnMut(&mut Ui<'_>, usize),
    ) -> (crate::NodeId, Range<usize>) {
        if !self.standalone && self.height.is_none() && embedded::in_scroll(ui) {
            return embedded::show(ui, count, self, key, render);
        }
        let scroll = scroll()
            .track_cross_scroll(self.track_cross_scroll)
            .virtual_snap(count, self.item_height, self.snap);
        if let Some(height) = self.item_height {
            let scroll = if let Some(index) = self.reveal.filter(|&i| i < count) {
                let top = index as f32 * height;
                scroll.reveal_range(Some(self.region(top, top + height).into()))
            } else {
                scroll.scroll_by(self.scroll_by)
            };
            virtual_rows(ui, scroll, count, height, self, key, render)
        } else {
            variable_rows(ui, scroll, count, self, key, render)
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

    // Lists and grids share the same scroll coverage, including the retained
    // overscan margin. Only the grouping of the mounted rows differs.
    pub(super) fn show_fixed(
        &self,
        ui: &mut Ui<'_>,
        scroll: super::Scroll,
        count: usize,
        row_height: f32,
        render: impl FnOnce(&mut Ui<'_>, Range<usize>),
    ) -> (crate::NodeId, Range<usize>) {
        let scroll = self.scroll(scroll, row_height);
        let fallback = self.height.is_none().then(|| ui.viewport_size()[1]);
        let mut rendered = 0..0;
        let id = scroll.show_virtual(ui, count, row_height, fallback, |ui, first, allocated| {
            let viewport = self.viewport(allocated, fallback);
            let visible = (viewport.max(row_height) / row_height).ceil() as usize;
            // A fractional offset can expose one extra row.
            let padded = visible.saturating_add(self.overscan.saturating_mul(2).max(1));
            let start = self.start(first, count);
            rendered = start..start.saturating_add(padded).min(count);
            let fixed = self.height.is_none().then_some((viewport, row_height));
            self.retain(ui, rendered.clone(), count, fixed, |index| {
                index as f32 * row_height
            });
            render(ui, rendered.clone());
        });
        (id, rendered)
    }
}

#[rustfmt::skip]
pub(super) fn virtual_rows(
    ui: &mut Ui<'_>,
    scroll: super::Scroll,
    count: usize,
    row_height: f32,
    window: RowWindow<'_>,
    row_key: &dyn Fn(usize) -> crate::Key,
    render_row: &mut dyn FnMut(&mut Ui<'_>, usize),
) -> (crate::NodeId, Range<usize>) {
    let row_height = row_height.max(1.);
    window.show_fixed(ui, scroll, count, row_height, |ui, range| {
        reconcile_virtual_snap(ui, count, row_key);
        let mut previous = 0;
        for index in window.indices(range, count) {
            fixed_row_spacer(ui, index - previous, row_height);
            previous = index + 1;
            column().with_key(row_key(index)).size(FULL, row_height).show(ui, |ui| {
                render_row(ui, index);
            });
        }
        fixed_row_spacer(ui, count - previous, row_height);
    })
}

#[rustfmt::skip]
fn variable_rows(
    ui: &mut Ui<'_>,
    scroll: super::Scroll,
    count: usize,
    mut window: RowWindow<'_>,
    row_key: &dyn Fn(usize) -> crate::Key,
    render_row: &mut dyn FnMut(&mut Ui<'_>, usize),
) -> (crate::NodeId, Range<usize>) {
    let est = window.estimate;
    let target = window.reveal.filter(|&index| index < count);
    let scroll = window.scroll(scroll, est);
    let fill = window.height.is_none().then(|| ui.viewport_size()[1]);
    window.keep_row = window.keep_row.or(target);
    let mut rendered = 0..0;
    let node = scroll.show_variable(
        ui,
        count,
        est,
        window.generation,
        fill,
        |ui, heights, offset, allocated, measured| {
            heights.seed(window.estimates);
            let viewport = window.viewport(allocated, fill).max(est);
            reconcile_virtual_snap(ui, count, row_key);
            let requested = if let Some(row) = target {
                let start = heights.top(row) as f32;
                let limits = window.region(start, heights.top(row + 1) as f32);
                if limits[0] < offset { limits[0] } else { offset.max(limits[1] - viewport) }
            } else {
                offset + window.scroll_by
            }.clamp(0., (heights.top(count) as f32 - viewport).max(0.));
            if (requested - offset).abs() > 0.01 {
                ui.scroll_content_to(requested);
            }
            let range = window.measured_range(heights.row_at(f64::from(requested)),
                heights.row_at(f64::from(requested + viewport)), count);
            window.retain(ui, range.clone(), count, None, |index| {
                heights.top(index) as f32
            });
            let spacer = |ui: &mut Ui<'_>, heights: &mut plico::VariableHeights, start, end| {
                if start < end {
                    let height = (heights.top(end) - heights.top(start)) as f32;
                    box_().key(("unmounted range", start)).size(FULL, height).show(ui);
                }
            };
            let mut previous = 0;
            measured.reserve(range.len() + 1);
            for index in window.indices(range.clone(), count) {
                spacer(ui, heights, previous, index);
                let (node, _) = column().with_key(row_key(index)).width_full().show_id(ui, |ui| {
                    render_row(ui, index);
                });
                // A one-shot request can precede both the first viewport allocation
                // and measurement of the target row (including its section header).
                if target == Some(index) {
                    if let Some(vertical) = window.reveal_region {
                        ui.reveal_in_scroll_region(node, vertical);
                    } else {
                        ui.reveal_in_scroll(node);
                    }
                }
                measured.push((index, node));
                previous = index + 1;
            }
            spacer(ui, heights, previous, count);
            rendered = range;
        },
    );
    (node, rendered)
}
