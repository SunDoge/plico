//! Snap geometry for rows that may not be mounted.

use std::cell::RefCell;

pub use plico::SnapTargets as VirtualSnapTargets;
use plico::{Align, RowSnapGeometry, Snap, VariableHeights};

use super::{Anchor, Destination};

/// Snap an entire virtual list or only selected rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualListSnap<'a> {
    pub mode: Snap,
    pub align: Align,
    /// Prepare sparse destinations once and reuse them across declarations.
    pub targets: Option<&'a VirtualSnapTargets>,
}

impl Default for VirtualListSnap<'_> {
    fn default() -> Self {
        Self {
            mode: Snap::None,
            align: Align::Start,
            targets: None,
        }
    }
}

#[derive(PartialEq)]
pub(in crate::widgets::scroll) struct VirtualRows {
    count: usize,
    stride: Option<f32>,
    align: Align,
    targets: Option<VirtualSnapTargets>,
}

impl VirtualRows {
    pub(in crate::widgets::scroll) fn new(
        count: usize,
        stride: Option<f32>,
        snap: VirtualListSnap<'_>,
    ) -> Self {
        Self {
            count,
            stride,
            align: snap.align,
            targets: snap.targets.cloned(),
        }
    }

    pub(super) fn has_targets(&self) -> bool {
        self.count != 0
            && self
                .targets
                .as_ref()
                .is_none_or(|targets| targets.has_rows_before(self.count))
    }

    pub(super) fn follows_end(&self) -> bool {
        self.count != 0 && self.targets.is_none()
    }

    pub(super) fn find(
        &self,
        heights: Option<&mut VariableHeights>,
        at: f32,
        from: Option<f32>,
        viewport: (f32, f32),
        retained_row: Option<usize>,
    ) -> Option<Destination> {
        let (view, range) = viewport;
        let measured = heights.map(RefCell::new);
        let bounds = |row| match &measured {
            Some(heights) => {
                let mut heights = heights.borrow_mut();
                [heights.top(row) as f32, heights.top(row + 1) as f32]
            }
            None => {
                let stride = self.stride.unwrap_or(1.);
                [row as f32 * stride, (row + 1) as f32 * stride]
            }
        };
        let (row, offset) = RowSnapGeometry {
            count: self.count,
            viewport: view,
            range,
            bounds: &bounds,
        }
        .find(self.align, self.targets.as_ref(), at, from, retained_row)?;
        let anchor = if self.follows_end() && range > 0. && offset == range {
            Anchor::End
        } else {
            Anchor::Row(row)
        };
        Some(Destination { anchor, offset })
    }
}
