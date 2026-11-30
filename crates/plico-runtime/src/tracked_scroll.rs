use crate::{adapter::Adapter, scroll_motion::ScrollAdvance};
use plico::{Animation, Engine, ScrollPosition, ScrollState, TrackedScrollMotion};
use std::time::Duration;
use taffy::NodeId;

impl Adapter {
    pub(super) fn tracked_port_position(&self, id: NodeId) -> Option<(ScrollPosition, bool)> {
        let metrics = self.placed[*self.placed_indices.get(&id)?].scroll;
        if !metrics.scrollable.contains(&true) {
            return None;
        }
        let rtl = self
            .tree
            .style(id)
            .is_ok_and(|style| style.direction == taffy::Direction::Rtl);
        let maximum = std::array::from_fn(|axis| {
            if metrics.scrollable[axis] {
                metrics.range[axis]
            } else {
                0.
            }
        });
        let physical = self
            .scroll_offsets
            .get(&id)
            .copied()
            .unwrap_or(metrics.offset);
        let mut offset = std::array::from_fn(|axis| physical[axis].clamp(0., maximum[axis]));
        if rtl {
            offset[0] = maximum[0] - offset[0];
        }
        Some((ScrollPosition { offset, maximum }, rtl))
    }

    pub(super) fn apply_tracked_scroll_requests(&mut self, engine: &Engine) -> bool {
        let mut changed = false;
        let now = engine.time().now;
        for entity in engine.tracked_scrolls() {
            let Some(id) = self.backend_id(entity) else {
                continue;
            };
            // Text inputs use an internal editor viewport, even when their
            // placed metrics also expose overlay scrollbar geometry.
            if self.input_layouts.contains_key(&entity) {
                continue;
            }
            let Some((position, rtl)) = self.tracked_port_position(id) else {
                continue;
            };
            let Some((state, request)) = engine.take_scroll_request(entity) else {
                continue;
            };
            changed |= self.take_over_scroll_port(id);
            let target = if let Some(animation) =
                request.animation.filter(|_| self.smooth_scroll_enabled)
            {
                if self
                    .tracked_scroll_motions
                    .get(&id)
                    .is_some_and(|motion| !motion.belongs_to(state))
                {
                    self.tracked_scroll_motions.remove(&id);
                }
                self.retarget_scroll_port(id, position, request.offset, animation, Some(state), now)
            } else {
                self.tracked_scroll_motions.remove(&id);
                request.offset
            };
            let moved = self.write_tracked_port(id, position, rtl, target);
            self.scroll_replay |= (moved[0] && engine.observes_scroll_axis(entity, 0))
                || (moved[1] && engine.observes_scroll_axis(entity, 1));
            changed |= moved.contains(&true);
        }
        changed
    }

    /// Stop competing input and snap state before an application scroll.
    pub(super) fn take_over_scroll_port(&mut self, id: NodeId) -> bool {
        self.stop_scroll_fling(id);
        let elastic = self
            .scroll_elastic
            .as_ref()
            .is_some_and(|elastic| elastic.port == id);
        if elastic {
            self.clear_scroll_elastic();
        }
        for axis in 0..2 {
            self.scroll_motions.remove(&(id, axis));
            self.scroll_snap_quiet.remove(&(id, axis));
            self.scroll_snap_rest.insert((id, axis), None);
        }
        elastic
    }

    pub(super) fn retarget_scroll_port(
        &mut self,
        id: NodeId,
        position: ScrollPosition,
        target: [f32; 2],
        animation: Animation,
        binding: Option<&ScrollState>,
        now: Duration,
    ) -> [f32; 2] {
        let motion = self.tracked_scroll_motions.entry(id).or_insert_with(|| {
            TrackedScrollMotion::new(None, position.offset, now, target, animation)
        });
        motion.bind(binding.cloned());
        motion.retarget(target, animation);
        let (offset, active) = motion.sample(now, position.maximum, false);
        if !active {
            self.tracked_scroll_motions.remove(&id);
        }
        offset
    }

    pub(super) fn advance_tracked_scrolls(
        &mut self,
        now: Duration,
        engine: &Engine,
    ) -> ScrollAdvance {
        let mut result = ScrollAdvance::default();
        if self.tracked_scroll_motions.is_empty() {
            return result;
        }
        let mut motions = std::mem::take(&mut self.tracked_scroll_motions);
        motions.retain(|&id, motion| {
            let Some(&entity) = self.reverse.get(&id) else {
                return false;
            };
            if !motion.binding_is_current(engine.scroll_state(entity)) {
                return false;
            }
            let Some((position, rtl)) = self.tracked_port_position(id) else {
                return false;
            };
            let (target, active) =
                motion.sample(now, position.maximum, !self.smooth_scroll_enabled);
            let moved = self.write_tracked_port(id, position, rtl, target);
            result.changed |= moved.contains(&true);
            result.declarations |= (moved[0] && engine.observes_scroll_axis(entity, 0))
                || (moved[1] && engine.observes_scroll_axis(entity, 1));
            if !active && !motion.is_bound() {
                // Animated element reveals rest at the nearest snap target.
                for (axis, maximum) in position.maximum.into_iter().enumerate() {
                    if maximum > 0. {
                        self.schedule_scroll_snap_at(engine, id, axis, now);
                    }
                }
            }
            active
        });
        self.tracked_scroll_motions = motions;
        result
    }

    fn write_tracked_port(
        &mut self,
        id: NodeId,
        position: ScrollPosition,
        rtl: bool,
        target: [f32; 2],
    ) -> [bool; 2] {
        let mut next = std::array::from_fn(|axis| target[axis].min(position.maximum[axis]));
        let moved = std::array::from_fn(|axis| next[axis] != position.offset[axis]);
        if moved.contains(&true) {
            if rtl {
                next[0] = position.maximum[0] - next[0];
            }
            self.scroll_offsets.insert(id, next);
        }
        moved
    }

    pub(super) fn report_tracked_scroll_positions(&self, engine: &Engine) -> bool {
        let mut changed = false;
        for entity in engine.tracked_scrolls() {
            if !self.input_layouts.contains_key(&entity)
                && let Some((position, _)) = self
                    .backend_id(entity)
                    .and_then(|id| self.tracked_port_position(id))
            {
                changed |= engine.report_scroll(entity, position);
            }
        }
        changed
    }
}
