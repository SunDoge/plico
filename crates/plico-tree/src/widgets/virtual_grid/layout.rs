//! Fixed grid geometry. Keep one parent for every mounted cell so crossing a
//! row boundary only changes placement, never its key or the cell's children.

use std::{cell::RefCell, rc::Rc};

use super::GridNavState;
use crate::widget::{Point, prelude::*};
use crate::widgets::virtual_list::{RowWindow, fixed_row_spacer};
use crate::widgets::{Scroll, ScrollWidget, scroll};

const GAP: f32 = 8.;

fn columns_for(width: f32, min_width: f32) -> usize {
    (((width + GAP) / (min_width + GAP)) as usize).max(1)
}

#[derive(Default)]
pub(super) struct GridLayout {
    pub(super) columns: usize,
    pub(super) rtl: bool,
    stride: f32,
    requested_width: Option<f32>,
    anchor: usize,
}

pub(super) struct GridViewport {
    pub(super) width: Length,
    pub(super) height: f32,
    pub(super) min_width: f32,
    pub(super) cell_height: f32,
}

impl GridLayout {
    fn prepare(
        &mut self,
        ui: &Ui<'_>,
        viewport: &GridViewport,
        count: usize,
        reveal: Option<usize>,
    ) -> (usize, Scroll) {
        let GridViewport {
            width,
            min_width,
            cell_height,
            ..
        } = *viewport;
        let owner = ui.tree.pod(ui.parent);
        // Reuse the last allocation for widths constrained by a parent. An
        // explicit size or an edge-to-edge viewport can often skip a second pass.
        let requested = match width {
            Length::Px(px) => px,
            _ => ui.viewport_width(),
        };
        let allocated = if owner.last_constraints.is_none()
            || (self.requested_width == Some(owner.size.width)
                && (width == FULL || matches!(width, Length::Px(_))))
        {
            requested
        } else {
            owner.size.width
        };
        self.requested_width = Some(requested);
        let columns = columns_for(allocated, min_width);
        let stride = cell_height + GAP;
        let mut scroll = scroll();
        if let Some(index) = reveal {
            // Selection and the leading item of the viewport are independent.
            self.anchor = 0;
            scroll = scroll.reveal_item(Some(index / columns), stride);
        } else if self.columns > 0 && (columns != self.columns || stride != self.stride) {
            // Small scrolls can use the retained overscan without declaring.
            // Consult the real scroll offset, not the last declared row.
            let offset = ui
                .first_child()
                .and_then(|id| ui.tree.get_widget::<ScrollWidget>(id))
                .map_or(0., ScrollWidget::offset);
            let first = (offset / self.stride).floor() as usize;
            if self.anchor / self.columns != first {
                self.anchor = first.saturating_mul(self.columns);
            }
            self.anchor = self.anchor.min(count.saturating_sub(1));
            let mut within = offset % self.stride;
            if stride != self.stride {
                within *= stride / self.stride;
            }
            scroll = scroll.scroll_to((self.anchor / columns) as f32 * stride + within);
        }
        self.columns = if count == 0 { 0 } else { columns };
        self.stride = stride;
        self.rtl = ui.direction().is_rtl();
        (columns, scroll)
    }
}

impl GridViewport {
    pub(super) fn show(
        &self,
        ui: &mut Ui<'_>,
        nav: Rc<RefCell<GridNavState>>,
        count: usize,
        reveal: Option<usize>,
        cell: &mut dyn FnMut(&mut Ui<'_>, usize),
    ) {
        let (columns, scroll) = nav.borrow_mut().layout.prepare(ui, self, count, reveal);
        let band = GridBand {
            columns,
            min_width: self.min_width,
            cell_height: self.cell_height,
            rtl: ui.direction().is_rtl(),
            revealing: reveal.is_some(),
            nav,
        };
        let rows = count.div_ceil(columns);
        let stride = self.cell_height + GAP;
        let window = RowWindow::overscanned(self.height, 2);
        window.show_fixed(ui, scroll, rows, stride, |ui, range| {
            fixed_row_spacer(ui, range.start, stride);
            ui.container(band, |ui| {
                let end = range.end.saturating_mul(columns).min(count);
                for i in range.start.saturating_mul(columns)..end {
                    cell(ui, i);
                }
            });
            fixed_row_spacer(ui, rows - range.end, stride);
        });
    }
}

struct GridBand {
    columns: usize,
    min_width: f32,
    cell_height: f32,
    rtl: bool,
    revealing: bool,
    nav: Rc<RefCell<GridNavState>>,
}

impl WidgetSpec for GridBand {
    // The leading spacer comes and goes. Never use its sibling index.
    fn explicit_key(&self) -> Option<Key> {
        Some(Key::of("grid band"))
    }

    retain_fields!(Self {
        LAYOUT_PAINT => columns, min_width, cell_height, rtl;
        LAYOUT => revealing;
        SYNC => nav;
    });
}

impl Widget for GridBand {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let count = cx.tree.pod(cx.node_id).children.len();
        let width = if constraints.max.width.is_finite() {
            constraints.max.width
        } else {
            constraints.min.width
        };
        let stride = self.cell_height + GAP;
        let size = constraints.constrain(Size::new(
            width,
            count.div_ceil(self.columns) as f32 * stride,
        ));
        if cx.tree.is_measuring() {
            cx.tree.defer_intrinsic_placement();
            return size;
        }
        let revealing = std::mem::take(&mut self.revealing);
        if count != 0 && columns_for(size.width, self.min_width) != self.columns {
            // Until flex assigns the real width, a one-shot reveal can target
            // a different row. Retry it only while correcting this layout.
            if revealing {
                self.nav.borrow_mut().last_selection = None;
            }
            cx.tree.layout_needs_rebuild = true;
        }
        let pitch = (f64::from(size.width) + f64::from(GAP)) / self.columns as f64;
        let scale = cx.device_scale();
        let snap = |x: f64| ((x * scale).round() / scale) as f32;
        for i in 0..count {
            let id = cx.tree.pod(cx.node_id).children[i].1;
            let col = i % self.columns;
            let col = if self.rtl {
                self.columns - 1 - col
            } else {
                col
            };
            // Only snap horizontal edges. Scrolling remains subpixel.
            let left = snap(col as f64 * pitch);
            let right = snap((col + 1) as f64 * pitch - f64::from(GAP));
            let cell = Size::new((right - left).max(0.), self.cell_height);
            cx.layout_child(id, BoxConstraints::tight(cell));
            cx.place_child(id, Point::new(left, (i / self.columns) as f32 * stride));
        }
        size
    }
}
