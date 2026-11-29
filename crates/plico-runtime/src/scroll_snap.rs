//! Scroll snap geometry and destinations, following MyGO ui/snap.go (MIT).
use crate::Adapter;
use plico::{Align, Engine, Position, Snap};
use std::time::Duration;
use taffy::NodeId;

const QUIET: Duration = Duration::from_millis(150);

#[derive(Clone, Copy)]
pub(super) struct SnapPoint {
    pub offset: f32,
    marker: Option<SnapMarker>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SnapMarker {
    Element(NodeId),
    Row(usize),
    VirtualEnd,
}

enum SnapSearch {
    Nearest,
    Beyond(f32),
    Marker(SnapMarker),
}

impl Adapter {
    /// Return the nearest resting point to an intended offset, optionally
    /// restricted to points beyond the current destination in its direction.
    pub(super) fn snap_destination(
        &self,
        engine: &Engine,
        index: usize,
        axis: usize,
        at: f32,
        from: Option<f32>,
    ) -> Option<SnapPoint> {
        if from == Some(at) {
            return None;
        }
        self.find_snap(
            engine,
            index,
            axis,
            at,
            from.map_or(SnapSearch::Nearest, SnapSearch::Beyond),
        )
    }

    fn find_snap(
        &self,
        engine: &Engine,
        index: usize,
        axis: usize,
        at: f32,
        search: SnapSearch,
    ) -> Option<SnapPoint> {
        let port = &self.placed[index];
        let mode = engine
            .node(*self.reverse.get(&port.node_id)?)?
            .style
            .layout
            .scroll_snap;
        if mode == Snap::None || !port.scroll.scrollable[axis] {
            return None;
        }
        let view = port.content_size[axis];
        let range = port.scroll.range[axis];
        if axis == 1 && !matches!(search, SnapSearch::Marker(SnapMarker::Element(_))) {
            let (from, row) = match search {
                SnapSearch::Nearest => (None, None),
                SnapSearch::Beyond(from) => (Some(from), None),
                SnapSearch::Marker(SnapMarker::Row(row)) => (None, Some(row)),
                SnapSearch::Marker(SnapMarker::VirtualEnd) => {
                    return engine
                        .virtual_snap_point(
                            self.reverse[&port.node_id],
                            view,
                            range,
                            range,
                            None,
                            None,
                        )
                        .filter(|&(_, offset)| offset == range)
                        .map(|_| SnapPoint {
                            offset: range,
                            marker: Some(SnapMarker::VirtualEnd),
                        });
                }
                SnapSearch::Marker(SnapMarker::Element(_)) => unreachable!(),
            };
            let row_is_retained = row.is_some();
            let entity = self.reverse[&port.node_id];
            if engine.has_virtual_snap_rows(entity) {
                return engine
                    .virtual_snap_point(entity, view, range, at, from, row)
                    .filter(|&(_, target)| {
                        row.is_some() || mode == Snap::Mandatory || (target - at).abs() <= view / 3.
                    })
                    .map(|(row, offset)| SnapPoint {
                        offset,
                        marker: Some(
                            if row_is_retained || range <= 0. || at != range || offset != range {
                                SnapMarker::Row(row)
                            } else {
                                SnapMarker::VirtualEnd
                            },
                        ),
                    })
                    .or_else(|| {
                        (mode == Snap::Mandatory)
                            .then_some(from)
                            .flatten()
                            .map(|offset| SnapPoint {
                                offset,
                                marker: None,
                            })
                    });
            }
        }
        let rtl = axis == 0
            && self
                .tree
                .style(port.node_id)
                .is_ok_and(|style| style.direction == taffy::Direction::Rtl);
        let mut best = None;
        let mut marked = false;
        let mut skip_depth = usize::MAX;
        for node in &self.placed[index + 1..] {
            if node.depth <= port.depth {
                break;
            }
            if node.depth > skip_depth {
                continue;
            }
            skip_depth = usize::MAX;
            let Some(declaration) = self
                .reverse
                .get(&node.node_id)
                .and_then(|&id| engine.node(id))
            else {
                continue;
            };
            let style = declaration.style;
            if style.absolute.is_some()
                || style.overlay
                || style.layout.position == Position::Absolute
            {
                skip_depth = node.depth;
                continue;
            }
            if style.scroll_x || style.scroll_y {
                // The nested scrollport may itself be a mark. Its children
                // only contribute to its own scrolling geometry.
                skip_depth = node.depth;
            }
            let Some(align) = style.layout.snap_alignment[axis] else {
                continue;
            };
            if matches!(search, SnapSearch::Marker(marker) if marker != SnapMarker::Element(node.node_id))
            {
                continue;
            }
            marked = true;
            let base = port.scroll.offset[axis] - port.content_origin[axis];
            let mut low = node.rect[axis] + base;
            let mut high = node.rect[axis + 2] + base - view;
            if high < low {
                let point = match align {
                    Align::Start if !rtl => low,
                    Align::End if rtl => low,
                    Align::Start | Align::End => high,
                    _ => (low + high) * 0.5,
                };
                low = point;
                high = point;
            }
            let target = at.clamp(low.clamp(0., range), high.clamp(0., range));
            if matches!(search, SnapSearch::Beyond(from) if (target - from) * (at - from).signum() <= 0.5)
            {
                continue;
            }
            let distance = (target - at).abs();
            if best.is_none_or(|(_, previous)| distance < previous) {
                best = Some((
                    SnapPoint {
                        offset: target,
                        marker: Some(SnapMarker::Element(node.node_id)),
                    },
                    distance,
                ));
            }
        }
        match best {
            Some((target, distance))
                if mode == Snap::Mandatory
                    || distance <= view / 3.
                    || matches!(search, SnapSearch::Marker(_)) =>
            {
                Some(target)
            }
            None if marked && mode == Snap::Mandatory => match search {
                SnapSearch::Beyond(offset) => Some(SnapPoint {
                    offset,
                    marker: None,
                }),
                _ => None,
            },
            _ => None,
        }
    }
}

impl Adapter {
    pub(super) fn scroll_snap_key(&mut self, engine: &Engine, key: &plico::KeyEvent) -> bool {
        let name = match key.key.as_str() {
            "Space" => " ",
            name => name,
        };
        let (axis, delta) = match name {
            "ArrowLeft" => (0, -40.),
            "ArrowRight" => (0, 40.),
            "ArrowUp" => (1, -40.),
            "ArrowDown" => (1, 40.),
            "PageUp" | "PageDown" | " " | "Home" | "End" => (1, 0.),
            _ => return false,
        };
        let focus = self.focused();
        let shifted_space = name == " " && key.modifiers == plico::Modifiers::SHIFT;
        if !(key.modifiers.is_empty() || shifted_space)
            || focus.is_some_and(|entity| engine.input(entity).is_some())
        {
            return false;
        }
        let mut cursor = focus
            .and_then(|e| self.backend_id(e))
            .and_then(|id| self.placed_indices.get(&id).copied())
            .or_else(|| {
                let (x, y) = self.pointer_position?;
                self.scroll_start_at(engine, plico_renderer::Point { x, y })
            });
        let now = engine.time().now;
        while let Some(index) = cursor {
            let node = &self.placed[index];
            let id = node.node_id;
            cursor = node
                .parent_node_id
                .and_then(|id| self.placed_indices.get(&id).copied());
            if !self.modal_allows(engine, self.reverse[&id]) || !node.scroll.scrollable[axis] {
                continue;
            }
            let from = self
                .scroll_motions
                .get(&(id, axis))
                .map_or(node.scroll.offset[axis], |motion| motion.target);
            let view = node.content_size[axis];
            let page = (view - 40.).max(view / 2.);
            let range = node.scroll.range[axis];
            let requested = match name {
                "Home" => 0.,
                "End" => range,
                "PageUp" => from - page,
                " " if shifted_space => from - page,
                "PageDown" | " " => from + page,
                _ => from + delta,
            }
            .clamp(0., range);
            self.tracked_scroll_motions.remove(&id);
            if requested == from {
                continue;
            }
            if let Some(target) = self.snap_destination(engine, index, axis, requested, Some(from))
                && target.offset != from
            {
                self.scrollbars.reveal(id, now);
                self.apply_snap(id, axis, target, self.smooth_scroll_enabled, now);
                return true;
            }
            if name == " "
                && engine
                    .node(self.reverse[&id])
                    .is_some_and(|node| node.style.layout.scroll_snap == Snap::None)
            {
                self.scrollbars.reveal(id, now);
                self.scroll_to(id, axis, requested, self.smooth_scroll_enabled, now);
                return true;
            }
        }
        false
    }
}

impl Adapter {
    pub(super) fn schedule_scroll_snap(&mut self, engine: &Engine, port: NodeId, axis: usize) {
        self.schedule_scroll_snap_at(engine, port, axis, engine.time().now.saturating_add(QUIET));
    }

    pub(super) fn schedule_scroll_snap_at(
        &mut self,
        engine: &Engine,
        port: NodeId,
        axis: usize,
        deadline: Duration,
    ) {
        if self
            .reverse
            .get(&port)
            .and_then(|&entity| engine.node(entity))
            .is_some_and(|node| node.style.layout.scroll_snap != Snap::None)
        {
            self.scroll_snap_quiet.insert((port, axis), deadline);
        }
    }

    pub(crate) fn scroll_snap_deadline(&self) -> Option<Duration> {
        self.scroll_snap_quiet
            .iter()
            .filter(|&(&(port, _), _)| !self.scroll_snap_held(port))
            .map(|(_, &deadline)| deadline)
            .min()
    }

    fn scroll_snap_held(&self, port: NodeId) -> bool {
        self.scroll_fling.is_some()
            || self.touch_pan_port() == Some(port)
            || self.scrollbar_drag.is_some_and(|(id, ..)| id == port)
    }

    pub(super) fn settle_scroll_snap(
        &mut self,
        now: Duration,
        engine: &Engine,
        result: &mut crate::scroll_motion::ScrollAdvance,
    ) {
        if !self
            .scroll_snap_deadline()
            .is_some_and(|deadline| deadline <= now)
        {
            return;
        }
        let due: Vec<_> = self
            .scroll_snap_quiet
            .iter()
            .filter_map(|(&key, &deadline)| {
                (deadline <= now && !self.scroll_snap_held(key.0)).then_some(key)
            })
            .collect();
        for (port, axis) in due {
            self.scroll_snap_quiet.remove(&(port, axis));
            let Some(&index) = self.placed_indices.get(&port) else {
                continue;
            };
            let offset = self.scroll_offsets[&port][axis];
            if let Some(target) = self.snap_destination(engine, index, axis, offset, None) {
                let animated = self.smooth_scroll_enabled && (target.offset - offset).abs() > 0.5;
                if !animated && target.offset != offset {
                    result.changed = true;
                    result.declarations |= engine.observes_scroll_axis(self.reverse[&port], axis);
                }
                self.apply_snap(port, axis, target, animated, now);
            }
        }
    }
}

impl Adapter {
    pub(super) fn apply_snap(
        &mut self,
        port: NodeId,
        axis: usize,
        point: SnapPoint,
        animated: bool,
        now: Duration,
    ) {
        if animated {
            self.scroll_to_snap(port, axis, point.offset, now);
        } else {
            self.scroll_to(port, axis, point.offset, false, now);
        }
        self.scroll_snap_rest.insert((port, axis), point.marker);
    }

    pub(super) fn snap_reveal(
        &self,
        engine: &Engine,
        port: NodeId,
        path: &[NodeId],
        axis: usize,
        at: f32,
    ) -> Option<SnapPoint> {
        let index = *self.placed_indices.get(&port)?;
        if engine.node(self.reverse[&port])?.style.layout.scroll_snap == Snap::None {
            return None;
        }
        let mut marker = None;
        for &element in path {
            let Some(node) = self.reverse.get(&element).and_then(|&e| engine.node(e)) else {
                continue;
            };
            if node.style.scroll_x || node.style.scroll_y {
                marker = None;
            }
            if marker.is_none() && node.style.layout.snap_alignment[axis].is_some() {
                marker = Some(element);
            }
        }
        self.find_snap(
            engine,
            index,
            axis,
            at,
            SnapSearch::Marker(SnapMarker::Element(marker?)),
        )
    }

    /// Preserve the marked element's identity across layout changes.
    pub(super) fn sync_scroll_snap_layout(&mut self, engine: &Engine) -> bool {
        let mut changed = false;
        let now = engine.time().now;
        for position in 0..self.scroll_indices.len() {
            let index = self.scroll_indices[position];
            let port = &self.placed[index];
            let id = port.node_id;
            let active_axes = port.scroll.scrollable;
            let mode = engine
                .node(self.reverse[&id])
                .unwrap()
                .style
                .layout
                .scroll_snap;
            if mode == Snap::None {
                self.scroll_snap_rest.remove(&(id, 0));
                self.scroll_snap_rest.remove(&(id, 1));
                continue;
            }
            for (axis, active) in active_axes.into_iter().enumerate() {
                if !active {
                    self.scroll_snap_rest.remove(&(id, axis));
                    continue;
                }
                let key = (id, axis);
                let at = self.scroll_offsets[&id][axis];
                let flight = self.scroll_motions.get(&key).map(|motion| motion.target);
                let goal = flight.unwrap_or(at);
                let had_marker = self.scroll_snap_rest.get(&key).is_some_and(Option::is_some);
                let target = match self.scroll_snap_rest.get(&key) {
                    Some(Some(marker)) => self
                        .find_snap(engine, index, axis, goal, SnapSearch::Marker(*marker))
                        .or_else(|| {
                            (mode == Snap::Mandatory)
                                .then(|| self.snap_destination(engine, index, axis, goal, None))
                                .flatten()
                        }),
                    None if mode == Snap::Mandatory => {
                        self.snap_destination(engine, index, axis, at, None)
                    }
                    _ => None,
                };
                if let Some(point) = target {
                    if point.offset != goal {
                        self.apply_snap(id, axis, point, flight.is_some(), now);
                        changed |= flight.is_none();
                    } else {
                        self.scroll_snap_rest.insert(key, point.marker);
                    }
                } else {
                    if had_marker && flight.is_some() {
                        self.scroll_to(id, axis, at, false, now);
                    }
                    self.scroll_snap_rest.insert(key, None);
                }
            }
        }
        changed
    }
}
