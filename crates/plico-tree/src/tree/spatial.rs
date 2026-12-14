//! Directional ranking adapted from MyGO ui/spatial.go @ 492277acc.
//! MIT, see licenses/mygo-MIT.txt.
use super::{EventResult, NodeId, Rect, Tree, UiEvent};

const EPS: f64 = 1. / 16.;

struct Candidate {
    id: NodeId,
    beam: bool,
    near: f64,
    far: f64,
    distance: f64,
    shared: usize,
}

impl Candidate {
    fn better(&self, other: &Self) -> bool {
        let before = self.far + EPS < other.near;
        let after = other.far + EPS < self.near;
        if self.beam != other.beam {
            return if self.beam {
                !(other.shared >= self.shared && after)
            } else {
                self.shared >= other.shared && before
            };
        }
        if !self.beam && self.shared != other.shared {
            return self.shared > other.shared;
        }
        before || (!after && self.distance + EPS < other.distance)
    }
}

impl Tree {
    /// Let unconsumed arrow keys navigate the current focus scope by position.
    /// Disabled by default. Map a remote or gamepad D-pad to the same key events.
    pub fn set_spatial_focus(&mut self, enabled: bool) {
        self.spatial_focus = enabled;
    }

    pub(super) fn spatial_arrow(&mut self, key: &str, event: &UiEvent) -> Option<EventResult> {
        // Normalize each direction to a search along positive X.
        let project: fn(Rect) -> Rect = match key {
            "ArrowRight" => |r| r,
            "ArrowLeft" => |r| Rect::new(-r.x1, r.y0, -r.x0, r.y1),
            "ArrowDown" => |r| Rect::new(r.y0, r.x0, r.y1, r.x1),
            "ArrowUp" => |r| Rect::new(-r.y1, r.x0, -r.y0, r.x1),
            _ => return None,
        };
        let root = self.inner.active_modal().unwrap_or(self.inner.root);
        let mut items = Vec::new();
        self.inner.collect_focusable(root, &mut items);
        let from = self
            .focused()
            .filter(|&id| self.inner.contains_node(root, id));
        let source = from.and_then(|id| self.rect_of(id)).map(project);
        let mut ancestors = Vec::new();
        let mut parent = from.and_then(|id| self.inner.pod(id).parent);
        while let Some(id) = parent {
            ancestors.push(id);
            parent = self.inner.pod(id).parent;
        }
        let mut best: Option<Candidate> = None;
        for id in items {
            let Some(rect) = self.visible_rect_of(id) else {
                continue;
            };
            if Some(id) == from || rect.is_zero_area() {
                continue;
            }
            let candidate = if let Some(src) = source {
                let dst = project(rect);
                if dst.x0 <= src.x0 || dst.x1 <= src.x1 {
                    continue;
                }
                let beam = dst.y0 < src.y1 && dst.y1 > src.y0;
                if !beam && dst.x0 < src.x1 {
                    continue;
                }
                let near = (dst.x0 - src.x1).max(0.);
                let minor = dst.center().y - src.center().y;
                let shared = ancestors
                    .iter()
                    .rev()
                    .take_while(|&&a| self.inner.contains_node(a, id))
                    .count();
                Candidate {
                    id,
                    beam,
                    near,
                    far: (dst.x1 - src.x1).max(1.),
                    distance: (13. * near * near + minor * minor).sqrt(),
                    shared,
                }
            } else {
                Candidate {
                    id,
                    beam: true,
                    near: 0.,
                    far: 0.,
                    distance: rect.x0.hypot(rect.y0),
                    shared: 0,
                }
            };
            if best.as_ref().is_none_or(|b| candidate.better(b)) {
                best = Some(candidate);
            }
        }
        let next = best?;
        // Give the current scroll region a chance to reveal another row before leaving it.
        for id in ancestors {
            if self.inner.contains_node(id, next.id) {
                break;
            }
            if self
                .inner
                .pod(id)
                .widget
                .as_deref()
                .is_some_and(|w| w.as_any().is::<crate::widgets::ScrollWidget>())
            {
                let reply = self.inner.dispatch_to(id, event);
                if reply.handled {
                    self.record_event_requests(&reply);
                    return Some(reply);
                }
            }
        }
        self.inner.focus_with_reveal(next.id);
        self.needs_paint = true;
        Some(EventResult {
            request_paint: true,
            ..EventResult::HANDLED
        })
    }
}
