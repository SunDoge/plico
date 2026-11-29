//! Project hosted view geometry from the same retained frame used for drawing and hit testing.

use crate::{Adapter, Engine};
use kurbo::Rect;
use plico::{EmbeddedViewKey, Entity, Kind};
use plico_renderer::platform::EmbeddedViewPlacement;
use std::collections::HashMap;
use taffy::NodeId;

impl Adapter {
    pub(super) fn embedded_view_placements(
        &self,
        engine: &Engine,
        views: &HashMap<Entity, EmbeddedViewKey>,
        scale: f64,
    ) -> Vec<(NodeId, EmbeddedViewPlacement)> {
        if views.is_empty() || !scale.is_finite() || scale <= 0. {
            return Vec::new();
        }
        let Some(root) = self.placed.first() else {
            return Vec::new();
        };
        let viewport = rect(root.rect.map(f64::from));
        let snap = |bounds: Rect| rect(edges(bounds).map(|c| (c * scale).round() / scale));

        let mut placements: Vec<(NodeId, EmbeddedViewPlacement)> = Vec::with_capacity(views.len());
        for (index, node) in self.placed.iter().enumerate() {
            let Some(&entity) = self.reverse.get(&node.node_id) else {
                continue;
            };
            let Some(&key) = views.get(&entity) else {
                continue;
            };
            let Some(visible) = self.visible_bounds(node.node_id) else {
                continue;
            };
            let [x, y] = node.content_origin.map(f64::from);
            let [w, h] = node.content_size.map(f64::from);
            if w <= 0. || h <= 0. {
                continue;
            }
            let box_rect = Rect::new(x, y, x + w, y + h);
            let [a, b, c, d, _, _] = node.world_transform.as_coeffs();
            let upright = b == 0. && c == 0. && a > 0. && d > 0.;
            // During a zoom, keep the CSS viewport stable in its own layout space.
            let scaled = upright && (a != 1. || d != 1.);
            let frame = if scaled {
                node.world_transform.transform_rect_bbox(snap(box_rect))
            } else {
                snap(node.world_transform.transform_rect_bbox(box_rect))
            };
            let clip = viewport
                .intersect(rect(visible.map(f64::from)))
                .intersect(frame);
            if !(clip.width() > 0. && clip.height() > 0.) {
                continue;
            }

            let interactive =
                node.paint.pointer_events && self.accepts_embedded_pointer(engine, entity);
            if let Some(previous) = placements
                .iter()
                .position(|(_, placement)| placement.key == key)
            {
                // A retained exit and a live page can show the same platform view.
                if !interactive || placements[previous].1.interactive {
                    continue;
                }
                placements.remove(previous);
            }
            let covers = if interactive {
                self.embedded_view_covers(engine, index, clip)
            } else {
                vec![edges(clip)]
            };
            let layout = if scaled { snap(box_rect) } else { frame };
            let radii = if upright {
                let [left, top, right, bottom] = node.rect.map(f64::from);
                let radii = node.paint.border_radii.inset_sides([
                    (y - top) as f32,
                    (right - x - w) as f32,
                    (bottom - y - h) as f32,
                    (x - left) as f32,
                ]);
                let (tl, tr, br, bl) = radii.as_f64_tuple();
                let max = layout.width().min(layout.height()) / 2.;
                [tl, tr, br, bl].map(|radius| radius.min(max))
            } else {
                [0.; 4]
            };
            placements.push((
                node.node_id,
                EmbeddedViewPlacement {
                    key,
                    frame: edges(frame),
                    clip: edges(clip),
                    layout_size: [layout.width(), layout.height()],
                    radii,
                    corner_smoothing: node.paint.corner_smoothing,
                    covers,
                    opacity: node.world_opacity.clamp(0., 1.),
                    interactive,
                },
            ));
        }
        placements
    }

    /// An isolated group renders into a separate target, so its erase cannot
    /// yet reach the window's backdrop.
    pub(super) fn can_open_embedded_view(&self, id: NodeId) -> bool {
        self.shared_flight(id).is_none()
            && self.placed_chain(id).all(|node| {
                node.paint.opacity == 1.
                    && node.paint.motion_opacity.unwrap_or(1.) == 1.
                    && node.paint.foreground_blur == 0.
            })
    }

    fn accepts_embedded_pointer(&self, engine: &Engine, entity: Entity) -> bool {
        self.modal_allows(engine, entity)
            && engine.node(entity).is_some_and(|node| !node.style.disabled)
    }

    fn embedded_view_covers(&self, engine: &Engine, index: usize, clip: Rect) -> Vec<[f64; 4]> {
        let mut covers: Vec<Rect> = Vec::new();
        for above in &self.placed[index + 1..] {
            let Some(&entity) = self.reverse.get(&above.node_id) else {
                continue;
            };
            let Some(node) = engine.node(entity) else {
                continue;
            };
            if node.kind == Kind::Overlay
                || !self.accepts_embedded_pointer(engine, entity)
                || !above.paint.pointer_events
            {
                continue;
            }
            if let Some(bounds) = self.visible_bounds(above.node_id) {
                let bounds = clip.intersect(rect(bounds.map(f64::from)));
                if bounds.width() > 0.
                    && bounds.height() > 0.
                    && !covers.iter().any(|cover| cover.contains_rect(bounds))
                {
                    covers.push(bounds);
                }
            }
        }
        covers.into_iter().map(edges).collect()
    }
}

fn rect([x0, y0, x1, y1]: [f64; 4]) -> Rect {
    Rect::new(x0, y0, x1, y1)
}

fn edges(rect: Rect) -> [f64; 4] {
    [rect.x0, rect.y0, rect.x1, rect.y1]
}
