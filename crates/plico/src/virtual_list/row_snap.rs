use std::{cell::RefCell, rc::Rc};

use super::VariableListState;
use crate::Align;
use std::collections::BTreeMap;

// Partition by alignment to keep target intervals ordered, including when
// adjacent rows choose different alignments.
const ALIGNS: [Align; 3] = [Align::Start, Align::Center, Align::End];

/// Explicit virtual row destinations, indexed by alignment for binary search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapTargets(Rc<[Vec<usize>; 3]>);

impl SnapTargets {
    /// Prepare row indices with start, center, or end alignment.
    /// Ignores rows outside the list and uses the last value for duplicates.
    pub fn new(targets: impl IntoIterator<Item = (usize, Align)>, count: usize) -> Self {
        let mut by_row = BTreeMap::new();
        for (row, align) in targets {
            if row < count {
                by_row.insert(row, align);
            }
        }
        let mut groups = [vec![], vec![], vec![]];
        for (row, align) in by_row {
            let group = ALIGNS
                .iter()
                .position(|&value| value == align)
                .expect("snap alignment must be start, center, or end");
            groups[group].push(row);
        }
        Self(Rc::new(groups))
    }

    pub fn has_rows_before(&self, count: usize) -> bool {
        self.0
            .iter()
            .any(|group| group.first().is_some_and(|&row| row < count))
    }

    pub fn alignment(&self, row: usize) -> Option<Align> {
        self.0
            .iter()
            .zip(ALIGNS)
            .find_map(|(rows, align)| rows.binary_search(&row).is_ok().then_some(align))
    }
}

pub(crate) struct VirtualSnapRows {
    pub(crate) epoch: u64,
    pub(crate) align: crate::Align,
    pub(super) geometry: SnapGeometry,
    pub(super) targets: Option<SnapTargets>,
}

pub(super) enum SnapGeometry {
    Fixed { count: usize, stride: f32 },
    Variable(Rc<RefCell<VariableListState>>),
}

impl VirtualSnapRows {
    pub(super) fn register(self, cx: &mut crate::UiContext<'_>) {
        let align = self.align;
        let changed = cx
            .engine
            .virtual_snap_rows
            .get(&cx.parent)
            .is_none_or(|old| old.align != align || old.targets != self.targets);
        cx.engine.virtual_snap_rows.insert(cx.parent, self);
        cx.engine.virtual_snap_targets_changed |= changed;
    }

    fn count(&self) -> usize {
        match &self.geometry {
            SnapGeometry::Fixed { count, .. } => *count,
            SnapGeometry::Variable(state) => state.borrow().heights.count,
        }
    }

    fn bounds(&self, row: usize) -> [f32; 2] {
        match &self.geometry {
            SnapGeometry::Fixed { stride, .. } => [row as f32 * stride, (row + 1) as f32 * stride],
            SnapGeometry::Variable(state) => {
                let mut state = state.borrow_mut();
                [
                    state.heights.top(row) as f32,
                    state.heights.top(row + 1) as f32,
                ]
            }
        }
    }
}

impl crate::Engine {
    #[doc(hidden)]
    pub fn has_virtual_snap_rows(&self, entity: crate::Entity) -> bool {
        self.virtual_snap_rows.get(&entity).is_some_and(|rows| {
            rows.count() != 0
                && rows
                    .targets
                    .as_ref()
                    .is_none_or(|targets| targets.has_rows_before(rows.count()))
        })
    }

    /// Virtual rows have geometry even offscreen. Return the nearest eligible
    /// row and offset without declaring intermediate content.
    #[doc(hidden)]
    pub fn virtual_snap_point(
        &self,
        entity: crate::Entity,
        view: f32,
        range: f32,
        at: f32,
        from: Option<f32>,
        retained_row: Option<usize>,
    ) -> Option<(usize, f32)> {
        let rows = self.virtual_snap_rows.get(&entity)?;
        RowSnapGeometry {
            count: rows.count(),
            viewport: view,
            range,
            bounds: &|row| rows.bounds(row),
        }
        .find(rows.align, rows.targets.as_ref(), at, from, retained_row)
    }
}

/// Search virtual row geometry without mounting any intermediate rows.
pub struct RowSnapGeometry<'a> {
    pub count: usize,
    pub viewport: f32,
    pub range: f32,
    pub bounds: &'a dyn Fn(usize) -> [f32; 2],
}

impl RowSnapGeometry<'_> {
    pub fn find(
        &self,
        align: Align,
        targets: Option<&SnapTargets>,
        at: f32,
        from: Option<f32>,
        retained_row: Option<usize>,
    ) -> Option<(usize, f32)> {
        let area = |index, align| {
            let [mut lo, bottom] = (self.bounds)(index);
            let mut hi = bottom - self.viewport;
            if hi < lo {
                let point = match align {
                    Align::Center => (lo + hi) * 0.5,
                    Align::End => hi,
                    _ => lo,
                };
                lo = point;
                hi = point;
            }
            [lo.clamp(0., self.range), hi.clamp(0., self.range)]
        };
        if let Some(row) = retained_row {
            if row >= self.count {
                return None;
            }
            let row_align = targets.map_or(Some(align), |targets| targets.alignment(row))?;
            let [lo, hi] = area(row, row_align);
            return Some((row, at.clamp(lo, hi)));
        }
        let find = |align, group: Option<&[usize]>| {
            let length = group.map_or(self.count, |group| {
                group.partition_point(|&row| row < self.count)
            });
            let row_at = |index| group.map_or(index, |group| group[index]);
            nearest(length, |index| area(row_at(index), align), at, from)
                .map(|(index, offset)| (row_at(index), offset))
        };
        match targets {
            Some(targets) => targets
                .0
                .iter()
                .zip(ALIGNS)
                .filter_map(|(group, align)| find(align, Some(group)))
                .min_by(|(row_a, a), (row_b, b)| {
                    (a - at)
                        .abs()
                        .total_cmp(&(b - at).abs())
                        .then(row_a.cmp(row_b))
                }),
            None => find(align, None),
        }
    }
}

fn nearest(
    count: usize,
    area: impl Fn(usize) -> [f32; 2],
    at: f32,
    from: Option<f32>,
) -> Option<(usize, f32)> {
    // Consecutive row areas are monotonic, including clamped end rows
    // and oversized rows that cover an interval of resting offsets.
    let first_where = |mut low: usize, mut high: usize, predicate: &dyn Fn([f32; 2]) -> bool| {
        while low < high {
            let middle = low + (high - low) / 2;
            if predicate(area(middle)) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low
    };
    let begin = from
        .filter(|&from| at > from)
        .map_or(0, |from| first_where(0, count, &|[_, hi]| hi > from + 0.5));
    let end = from.filter(|&from| at < from).map_or(count, |from| {
        first_where(begin, count, &|[lo, _]| lo >= from - 0.5)
    });
    let next = first_where(begin, end, &|[_, hi]| hi >= at);
    [next.checked_sub(1), Some(next)]
        .into_iter()
        .flatten()
        .filter(|&row| row >= begin && row < end)
        .map(|row| {
            let [lo, hi] = area(row);
            (row, at.clamp(lo, hi))
        })
        .filter(|&(_, target)| from.is_none_or(|from| (target - from) * (at - from).signum() > 0.5))
        .min_by(|(_, a), (_, b)| (a - at).abs().total_cmp(&(b - at).abs()))
}
