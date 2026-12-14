//! Retained snap areas follow MyGO ui/snap.go at
//! 303e701dba04b56b740b5e68282ea5b6df2d98f8 (MIT, licenses/MyGo-MIT.txt).

use std::time::Duration;

use plico::{Align, Snap};

use super::{ScrollAxis, ScrollWidget};
use crate::{Key, NodeId, tree::TreeInner, widget::EventResult};

mod virtual_rows;
pub(super) use virtual_rows::VirtualRows;
pub use virtual_rows::{VirtualListSnap, VirtualSnapTargets};

pub(super) const QUIET: Duration = Duration::from_millis(150);
const EPSILON: f32 = 0.5;
const ROW_KEY_SEARCH_RADIUS: usize = 1_000;

#[derive(Clone, Copy)]
struct Area {
    node: NodeId,
    start: f32,
    end: f32,
    align: Align,
}

impl Area {
    fn offset(self, at: f32, viewport: f32, range: f32) -> f32 {
        let end = self.end - viewport;
        let offset = if end >= self.start {
            at.clamp(self.start, end)
        } else {
            match self.align {
                Align::Start => self.start,
                Align::End => end,
                _ => (self.start + end) * 0.5,
            }
        };
        offset.clamp(0., range)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Node(NodeId),
    Row(usize),
    End,
}

#[derive(Clone, Copy)]
struct Destination {
    anchor: Anchor,
    offset: f32,
}

pub(super) struct SnapState {
    pub(super) mode: Snap,
    areas: Vec<Area>,
    anchor: Option<Anchor>,
    row_key: Option<Key>,
    pub(super) virtual_rows: Option<VirtualRows>,
    fresh: bool,
}

impl SnapState {
    pub(super) fn new(mode: Snap, virtual_rows: Option<VirtualRows>) -> Self {
        Self {
            mode,
            areas: Vec::new(),
            anchor: None,
            row_key: None,
            virtual_rows,
            fresh: true,
        }
    }

    pub(super) fn clear_areas(&mut self) {
        self.areas.clear();
    }

    pub(super) fn collect(
        &mut self,
        tree: &TreeInner,
        id: NodeId,
        axis: ScrollAxis,
        rtl: bool,
        leading: f32,
    ) {
        if self.virtual_rows.is_some() {
            return;
        }
        let pod = tree.pod(id);
        let Some(widget) = pod.widget.as_deref() else {
            return;
        };
        if pod.layout_hidden || widget.is_overlay() || widget.is_inert() {
            return;
        }
        if widget
            .as_any()
            .downcast_ref::<super::super::flex::FlexWidget>()
            .is_some_and(|widget| widget.box_style().position == crate::Position::Absolute)
        {
            return;
        }
        let extent = axis.size(pod.size).height;
        if let Some(align) = widget
            .as_any()
            .downcast_ref::<super::super::flex::FlexWidget>()
            .and_then(super::super::flex::FlexWidget::scroll_snap_align)
            && leading.is_finite()
            && extent.is_finite()
        {
            self.areas.push(Area {
                node: id,
                start: leading,
                end: leading + extent,
                align,
            });
        }
        if widget.as_any().is::<ScrollWidget>() {
            return;
        }
        for &(_, child) in &pod.children {
            let item = tree.pod(child);
            let (_, position) = axis.orient(item.origin.x, item.origin.y);
            let distance = if rtl {
                extent - position - axis.size(item.size).height
            } else {
                position
            };
            self.collect(tree, child, axis, rtl, leading + distance);
        }
    }

    fn closest_area(
        &self,
        at: f32,
        beyond: Option<f32>,
        viewport: f32,
        range: f32,
    ) -> Option<Destination> {
        let direction = beyond.map(|from| (at - from).signum());
        self.areas
            .iter()
            .copied()
            .filter_map(|area| {
                let offset = area.offset(at, viewport, range);
                if let Some((from, direction)) = beyond.zip(direction)
                    && (offset - from) * direction <= EPSILON
                {
                    return None;
                }
                (self.mode == Snap::Mandatory || (offset - at).abs() <= viewport / 3.).then_some(
                    Destination {
                        anchor: Anchor::Node(area.node),
                        offset,
                    },
                )
            })
            .min_by(|a, b| (a.offset - at).abs().total_cmp(&(b.offset - at).abs()))
    }

    fn clear_anchor(&mut self) {
        self.anchor = None;
        self.row_key = None;
    }

    fn remember(&mut self, anchor: Anchor) {
        if self.anchor != Some(anchor) {
            self.row_key = None;
        }
        self.anchor = Some(anchor);
    }

    pub(super) fn reconcile_row(&mut self, count: usize, key: &dyn Fn(usize) -> Key) {
        let Some(Anchor::Row(row)) = self.anchor.filter(|_| count > 0) else {
            return;
        };
        let index = row.min(count - 1);
        let selected = key(index);
        if let Some(previous) = self.row_key
            && selected != previous
        {
            // Keep the same item through local insertions and removals.
            for distance in 1..=ROW_KEY_SEARCH_RADIUS {
                let candidates = [index.checked_sub(distance), index.checked_add(distance)];
                if let Some(found) = candidates
                    .into_iter()
                    .flatten()
                    .find(|&candidate| candidate < count && key(candidate) == previous)
                {
                    self.anchor = Some(Anchor::Row(found));
                    return;
                }
            }
        }
        self.anchor = Some(Anchor::Row(index));
        self.row_key = Some(selected);
    }

    fn has_targets(&self) -> bool {
        self.virtual_rows
            .as_ref()
            .map_or(!self.areas.is_empty(), VirtualRows::has_targets)
    }

    fn closest(
        &self,
        at: f32,
        from: Option<f32>,
        viewport: (f32, f32),
        heights: Option<&mut plico::VariableHeights>,
    ) -> Option<Destination> {
        let (view, range) = viewport;
        if let Some(rows) = &self.virtual_rows {
            let target = rows.find(heights, at, from, viewport, None)?;
            return (self.mode == Snap::Mandatory || (target.offset - at).abs() <= view / 3.)
                .then_some(target);
        }
        self.closest_area(at, from, view, range)
    }

    pub(super) fn prepare_reflow(
        &mut self,
        offset: f32,
        goal: Option<f32>,
        viewport: (f32, f32),
        commanded: bool,
        waiting: bool,
        mut heights: Option<&mut plico::VariableHeights>,
    ) -> Option<f32> {
        let fresh = std::mem::take(&mut self.fresh);
        if commanded {
            self.clear_anchor();
            return None;
        }
        if waiting {
            return None;
        }
        let (view, range) = viewport;
        let position = goal.unwrap_or(offset);
        let previous = match self.anchor {
            Some(Anchor::Node(id)) => self
                .areas
                .iter()
                .find(|area| area.node == id)
                .map(|area| area.offset(position, view, range)),
            Some(Anchor::Row(row)) => self.virtual_rows.as_ref().and_then(|rows| {
                rows.find(heights.as_deref_mut(), position, None, viewport, Some(row))
                    .map(|target| target.offset)
            }),
            Some(Anchor::End)
                if self
                    .virtual_rows
                    .as_ref()
                    .is_some_and(VirtualRows::follows_end) =>
            {
                Some(range)
            }
            Some(Anchor::End) => None,
            None => None,
        };
        if previous.is_some() {
            return previous;
        }
        if self.anchor.is_some() || fresh && self.mode == Snap::Mandatory {
            self.clear_anchor();
            let target = self
                .closest(
                    position,
                    goal.map(|_| offset),
                    viewport,
                    heights.as_deref_mut(),
                )
                .or_else(|| self.closest(position, None, viewport, heights))?;
            self.remember(target.anchor);
            return Some(target.offset);
        }
        None
    }
}

impl ScrollWidget {
    pub(super) fn snap_viewport(&self) -> f32 {
        let padding = self.style.padding;
        let (_, space) = self
            .axis
            .orient(padding.left + padding.right, padding.top + padding.bottom);
        (self.primary.viewport - space).max(0.)
    }

    pub(super) fn clear_snap_anchor(&mut self) {
        if let Some(snap) = &mut self.snap {
            snap.clear_anchor();
        }
    }

    pub(super) fn snap_notch(
        &mut self,
        delta: f32,
        now: Duration,
        smooth: bool,
    ) -> Option<EventResult> {
        let snap = self.snap.as_deref()?;
        if !snap.has_targets() || delta == 0. || !delta.is_finite() {
            return None;
        }
        let range = self.max_scroll();
        let from = self.primary_wheel_target().unwrap_or(self.primary.offset);
        let wanted = (from + delta).clamp(0., range);
        let viewport = (self.snap_viewport(), range);
        let heights = self.variable.as_mut().map(|rows| &mut rows.heights);
        let target = (wanted != from)
            .then(|| snap.closest(wanted, Some(from), viewport, heights))
            .flatten();
        match target {
            Some(target) => Some(self.start_snap(target, now, smooth)),
            None if snap.mode == Snap::Mandatory => Some(EventResult::IGNORED),
            None => None,
        }
    }

    pub(super) fn settle_snap(&mut self, now: Duration, reduced: bool) -> EventResult {
        if self.snap.is_none() || self.snap_at.is_none_or(|deadline| now < deadline) {
            return EventResult::IGNORED;
        }
        self.snap_at = None;
        let viewport = (self.snap_viewport(), self.max_scroll());
        let heights = self.variable.as_mut().map(|rows| &mut rows.heights);
        let target = self
            .snap
            .as_deref()
            .and_then(|snap| snap.closest(self.primary.offset, None, viewport, heights));
        target.map_or(EventResult::IGNORED, |target| {
            self.start_snap(target, now, !reduced)
        })
    }

    fn start_snap(&mut self, target: Destination, now: Duration, smooth: bool) -> EventResult {
        self.snap.as_mut().unwrap().remember(target.anchor);
        self.snap_at = None;
        if smooth && (target.offset - self.primary.offset).abs() > Self::OFFSET_EPSILON {
            self.queue_primary_wheel_target(target.offset, now);
            self.bars.reveal(now);
            EventResult {
                request_paint: true,
                ..EventResult::HANDLED
            }
        } else {
            self.wheel_motion = None;
            self.scroll_axis_with_tolerance(self.axis, target.offset, 0.)
        }
    }

    pub(crate) fn apply_focus_snap(
        &mut self,
        mut marker: Option<NodeId>,
        tree: &TreeInner,
        port: NodeId,
    ) -> kurbo::Vec2 {
        let Some(snap) = self.snap.as_deref().filter(|_| !self.style.disabled) else {
            return kurbo::Vec2::ZERO;
        };
        let matching = loop {
            let Some(id) = marker.filter(|&id| id != port) else {
                break None;
            };
            if let Some(area) = snap.areas.iter().find(|area| area.node == id) {
                break Some(*area);
            }
            marker = tree.get_pod(id).and_then(|pod| pod.parent);
        };
        let previous = self.primary.offset;
        if let Some(area) = matching {
            let target = area.offset(self.primary.offset, self.snap_viewport(), self.max_scroll());
            self.start_snap(
                Destination {
                    anchor: Anchor::Node(area.node),
                    offset: target,
                },
                tree.event_time,
                false,
            );
        }
        self.axis.shift(f64::from(
            self.logical_delta(self.primary.offset - previous),
        ))
    }
}
