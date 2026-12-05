//! Element reveal follows MyGO `74c3f26d8725e839a611e7ce0ef38388a906db20`,
//! `ui/scroll.go` and `ui/wheel.go`, MIT; see `licenses/MyGo-MIT.txt`.

use crate::Adapter;
use plico::{Engine, Entity, ScrollAlign, ScrollIntoViewOptions};

impl Adapter {
    pub(super) fn reveal_scroll_targets(
        &mut self,
        engine: &mut Engine,
        fallback: Option<Entity>,
    ) -> Option<bool> {
        let requests = engine.take_reveal_requests();
        let mut composed = None;
        if let Some(target) = fallback.filter(|target| !requests.iter().any(|(id, _)| id == target))
        {
            composed = self.reveal_scroll_target(engine, target, ScrollIntoViewOptions::default());
        }
        for (target, options) in requests {
            composed = self
                .reveal_scroll_target(engine, target, options)
                .or(composed);
        }
        self.clear_text_selection_reveal();
        composed
    }

    fn reveal_scroll_target(
        &mut self,
        engine: &Engine,
        target: Entity,
        options: ScrollIntoViewOptions,
    ) -> Option<bool> {
        let target_id = self.backend_id(target)?;
        self.placed_indices.get(&target_id)?;
        let chain: Vec<_> = self
            .placed_ancestors(target_id)
            .map(|p| p.node_id)
            .collect();
        let animation = options.animation.filter(|_| self.smooth_scroll_enabled);
        // Nearest reveals preserve the existing focus-to-snap behavior.
        let use_snap = options == ScrollIntoViewOptions::default();
        let ring = engine
            .node(target)
            .filter(|node| self.focused == Some(target) && !node.style.suppress_focus_ring)
            .map_or(0., |node| {
                let metrics = engine.theme().metrics;
                (metrics.resolved_focus_ring_width()
                    + node
                        .style
                        .focus_ring_offset
                        .unwrap_or(metrics.focus_ring_offset))
                .max(0.)
            });
        let now = engine.time().now;
        let mut composed = None;
        let mut projected = [0.; 2];
        let mut child = target_id;
        for (index, &id) in chain.iter().enumerate() {
            let absolute = self
                .tree
                .style(child)
                .is_ok_and(|style| style.position == taffy::Position::Absolute);
            child = id;
            if absolute {
                continue;
            }
            let Some((position, rtl)) = self.tracked_port_position(id) else {
                continue;
            };
            let scroll = self.placed[self.placed_indices[&id]].scroll;
            let caret = self.custom_input_caret(engine, target);
            let reach = if caret.is_some() { 0. } else { ring };
            let target_bounds = self
                .inline_focus_bounds(engine, target)
                .or(caret)
                .or_else(|| self.text_selection_reveal_bounds(target))
                .unwrap_or(self.placed[self.placed_indices[&target_id]].rect);
            let mut next = scroll.offset;
            for (axis, offset) in next.iter_mut().enumerate() {
                if !scroll.scrollable[axis] {
                    continue;
                }
                let (bounds, alignment) = if axis == 0 {
                    (
                        self.inline_reveal_port(engine, target_id, &chain[..index], scroll.port),
                        if rtl {
                            flip(options.inline)
                        } else {
                            options.inline
                        },
                    )
                } else {
                    (Some([scroll.port[1], scroll.port[3]]), options.block)
                };
                let Some(bounds) = bounds else {
                    continue;
                };
                // The control takes priority when the port cannot fit its entire ring.
                let spare = bounds[1] - bounds[0] - (target_bounds[axis + 2] - target_bounds[axis]);
                let margin = reach.min((spare * 0.5).max(0.));
                let target = [
                    target_bounds[axis] + projected[axis] - margin,
                    target_bounds[axis + 2] + projected[axis] + margin,
                ];
                let at = (*offset + align_delta(alignment, target, bounds))
                    .clamp(0., scroll.range[axis]);
                if use_snap {
                    self.scroll_motions.remove(&(id, axis));
                    if let Some(point) = self.snap_reveal(engine, id, &chain[..index], axis, at) {
                        *offset = point.offset;
                        self.apply_snap(id, axis, point, false, now);
                    } else if at != *offset {
                        self.scroll_snap_quiet.remove(&(id, axis));
                        if let Some(rest) = self.scroll_snap_rest.get_mut(&(id, axis)) {
                            *rest = None;
                        }
                        *offset = at;
                    }
                } else {
                    *offset = at;
                }
            }
            if next == scroll.offset {
                continue;
            }
            if use_snap {
                self.stop_scroll_fling(id);
            } else {
                self.take_over_scroll_port(id);
            }
            if let Some(animation) = animation {
                for axis in 0..2 {
                    projected[axis] += scroll.offset[axis] - next[axis];
                }
                if rtl {
                    next[0] = position.maximum[0] - next[0];
                }
                self.retarget_scroll_port(id, position, next, animation, None, now);
            } else {
                self.tracked_scroll_motions.remove(&id);
                if let Some(&entity) = self.reverse.get(&id) {
                    self.scroll_replay |= (0..2).any(|axis| {
                        next[axis] != scroll.offset[axis]
                            && engine.observes_scroll_axis(entity, axis)
                    });
                }
                self.scroll_offsets.insert(id, next);
                composed = Some(self.rebuild_placed(self.nodes[&engine.root()].id));
            }
        }
        composed
    }
}

fn flip(alignment: ScrollAlign) -> ScrollAlign {
    match alignment {
        ScrollAlign::Start => ScrollAlign::End,
        ScrollAlign::End => ScrollAlign::Start,
        other => other,
    }
}

fn align_delta(alignment: ScrollAlign, [start, end]: [f32; 2], [lo, hi]: [f32; 2]) -> f32 {
    match alignment {
        ScrollAlign::Start => start - lo,
        ScrollAlign::Center => (start - lo + end - hi) * 0.5,
        ScrollAlign::End => end - hi,
        ScrollAlign::Nearest if start < lo => start - lo,
        ScrollAlign::Nearest if end > hi => (end - hi).min(start - lo),
        ScrollAlign::Nearest => 0.,
    }
}
