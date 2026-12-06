//! Lay out anchored panels at their destination, then present the current pose.
use super::*;

mod attachment;
mod visible_anchors;
use attachment::{edges, place_axis};
use visible_anchors::VisibleAnchors;

fn side_attachment(
    anchor: [f32; 4],
    panel_width: f32,
    gap: f32,
    left: f32,
    right: f32,
    rtl: bool,
) -> (f32, f32) {
    let before = (anchor[0] - gap).clamp(left, right);
    let after = (anchor[2] + gap).clamp(left, right);
    let before_space = before - left;
    let after_space = right - after;
    let preferred = if rtl { before_space } else { after_space };
    let other = if rtl { after_space } else { before_space };
    let use_before = rtl ^ (panel_width > preferred && other > preferred);
    if use_before {
        (before - panel_width.min(before_space), before_space)
    } else {
        (after, after_space)
    }
}
use crate::popup_motion::{PopupMotion, smoothstep};
use crate::shader::{PopupOptics, SurfacePose};
use plico_renderer::layout::PlacedNode;
use plico_renderer::style::{CornerRadii, IrLength, MotionTransform};
// MyGO's ui/runtime.go repaintFrame reuses laid-out elements when only
// their pose or draw callbacks change (reference revision f651b106).
pub(super) struct PopupPlacement {
    root: Entity,
    anchor: NodeId,
    anchor_bounds: [f32; 4],
    panel: NodeId,
    intrinsic_size: [f32; 2],
    face: Option<Entity>,
    content: Option<PopupContent>,
    flip: bool,
}

struct PopupContent {
    id: NodeId,
    clip: Option<[f32; 4]>,
    radii: CornerRadii,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PopoverUpdate {
    Layout,
    Scroll,
    Presentation,
}

impl Adapter {
    // Compare the resolved visual boxes after presentation transforms compose.
    // Only attached panels matter; a moving subtree can carry unused anchors.
    pub(super) fn popup_anchor_moved(&self) -> bool {
        self.popup_placements
            .iter()
            .any(|p| self.visual_bounds(p.anchor) != Some(p.anchor_bounds))
    }

    pub(super) fn popup_focus_anchors(&self) -> impl Iterator<Item = (Entity, Entity)> + '_ {
        self.popup_placements
            .iter()
            .filter_map(|placement| Some((placement.root, *self.reverse.get(&placement.anchor)?)))
    }

    fn popup_anchor_bounds(
        &self,
        engine: &Engine,
        token: u64,
        anchors: &mut Option<VisibleAnchors>,
    ) -> Option<(NodeId, [f32; 4])> {
        let mut nodes = self.placed.iter().map(|p| p.node_id);
        let anchor_id = |node| engine.node(*self.reverse.get(&node)?)?.style.anchor_id;
        let visible = match anchors {
            Some(anchors) => anchors.find(nodes, token, anchor_id),
            None => nodes.find(|&node| anchor_id(node) == Some(token)),
        };
        let id = visible.or_else(|| {
            let original = modal::find_anchor(engine, engine.root(), token)?;
            self.backend_id(engine.toolbar_overflow_proxy(original)?)
        })?;
        self.visual_bounds(id).map(|bounds| (id, bounds))
    }

    fn popup_placement_anchor(
        &self,
        engine: &Engine,
        root: Entity,
        previous: Option<&PopupPlacement>,
        anchors: &mut Option<VisibleAnchors>,
    ) -> Option<(NodeId, [f32; 4])> {
        let token = engine.node(root)?.style.popup_anchor?;
        if let Some(previous) = previous
            && let Some(entity) = self.reverse.get(&previous.anchor)
            && engine
                .node(*entity)
                .is_some_and(|node| node.style.anchor_id == Some(token))
            && let Some(bounds) = self.visual_bounds(previous.anchor)
        {
            return Some((previous.anchor, bounds));
        }
        self.popup_anchor_bounds(engine, token, anchors)
    }

    pub(super) fn position_popovers(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        width: f32,
        height: f32,
    ) {
        let update = if self.geometry_dirty || self.popup_motion_changed {
            PopoverUpdate::Layout
        } else {
            PopoverUpdate::Scroll
        };
        self.layout_popovers(engine, tcx, width, height, update);
    }

    pub(super) fn reposition_moving_popovers(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        width: f32,
        height: f32,
    ) {
        let update = if self.popup_motion_changed {
            PopoverUpdate::Layout
        } else {
            PopoverUpdate::Presentation
        };
        self.layout_popovers(engine, tcx, width, height, update);
    }

    fn layout_popovers(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        width: f32,
        height: f32,
        update: PopoverUpdate,
    ) {
        // Like MyGO reattach, movement of the anchor preserves the panel's
        // measured size. Anchor-width controls still need fresh measurement.
        let mut retained: std::collections::HashMap<_, _> = self
            .popup_placements
            .drain(..)
            .filter(|p| {
                update != PopoverUpdate::Layout
                    && engine.node(p.root).is_some_and(|n| {
                        !n.style.popup_keeps_focus
                            && (update == PopoverUpdate::Scroll
                                || n.style.layout.popup_attachment.is_some())
                    })
                    && self
                        .reverse
                        .get(&p.panel)
                        .and_then(|e| engine.node(*e))
                        .is_some_and(|n| n.style.role != Some(plico::WidgetRole::ListBox))
            })
            .map(|p| (p.root, p))
            .collect();
        let roots: Vec<_> = engine
            .node(engine.root())
            .unwrap()
            .children
            .iter()
            .copied()
            .filter(|e| {
                engine
                    .node(*e)
                    .is_some_and(|n| n.style.popup_anchor.is_some())
            })
            .collect();
        if roots.is_empty() {
            return;
        }
        let mut anchors = (roots.len() > 1).then(VisibleAnchors::default);
        let viewport = [width, height];
        // Measure at viewport constraints first; a previously flipped/clamped panel must
        // be allowed to grow again when the window or anchor moves.
        let mut measure = false;
        for root in &roots {
            if let Some(panel) = engine
                .node(*root)
                .unwrap()
                .children
                .iter()
                .find(|e| engine.node(**e).is_some_and(|n| n.kind == Kind::Dialog))
            {
                let id = self.nodes[panel].id;
                if retained.contains_key(root) {
                    continue;
                }
                measure |= self.tree.dirty(id).unwrap();
                let mut style = self.tree.style(id).unwrap().clone();
                style.position = Position::Absolute;
                let overlay = engine.node(*root).unwrap();
                let panel_style = engine.node(*panel).unwrap().style;
                let [horizontal_edge, vertical_edge] = edges(overlay.style.layout, viewport);
                let maximum = viewport[0] - 2. * horizontal_edge;
                style.max_size.width = length(if overlay.style.layout.popup_attachment.is_some() {
                    maximum.min(panel_style.max_width.unwrap_or(f32::MAX))
                } else {
                    maximum
                });
                let fit_select = panel_style.role == Some(plico::WidgetRole::ListBox)
                    && panel_style.width.is_none();
                if fit_select {
                    // The previous placement fixed both width and horizontal
                    // position. Start intrinsic measurement from the viewport.
                    style.size.width = auto();
                    style.min_size.width = length(0.);
                    style.inset.left = length(0.);
                }
                if (overlay.style.popup_keeps_focus || fit_select)
                    && let Some((_, bounds)) = overlay
                        .style
                        .popup_anchor
                        .and_then(|token| self.popup_anchor_bounds(engine, token, &mut anchors))
                {
                    let anchor_width = (bounds[2] - bounds[0]).clamp(0., maximum);
                    if fit_select {
                        style.min_size.width = length(anchor_width);
                    } else {
                        style.size.width = length(anchor_width);
                    }
                }
                style.max_size.height = length(
                    engine
                        .node(*panel)
                        .unwrap()
                        .style
                        .max_height
                        .unwrap_or(f32::MAX)
                        .min(viewport[1] - 2. * vertical_edge),
                );
                measure |= self.set_popup_layout_style(id, style);
            }
        }
        if measure {
            self.relayout_popovers(engine, tcx, width, height, &mut anchors);
        }
        let mut fresh_projection = measure;
        let single_scroll = roots.len() == 1
            && update == PopoverUpdate::Scroll
            && !self.presentation_dirty
            && self.presentation_roots.is_empty();
        // Full-viewport absolute portals are independent when every anchor
        // lives outside them. Resolve those anchors once and commit placement
        // together. A nested anchor needs the previous panel's final geometry.
        let independent_anchors = (roots.len() > 1)
            .then(|| {
                roots
                    .iter()
                    .map(|&root| {
                        let anchor = self.popup_placement_anchor(
                            engine,
                            root,
                            retained.get(&root),
                            &mut anchors,
                        )?;
                        let entity = *self.reverse.get(&anchor.0)?;
                        let inside_popup =
                            std::iter::successors(Some(entity), |&e| engine.parent(e))
                                .any(|e| roots.contains(&e));
                        (!inside_popup).then_some(anchor)
                    })
                    .collect::<Option<Vec<_>>>()
            })
            .flatten();
        let mut deferred_content = Vec::new();
        let mut deferred_portals = Vec::new();
        for (index, root) in roots.into_iter().enumerate() {
            let previous = retained.remove(&root);
            let retained_placement = previous.is_some();
            let anchor = independent_anchors.as_ref().map_or_else(
                || self.popup_placement_anchor(engine, root, previous.as_ref(), &mut anchors),
                |anchors| Some(anchors[index]),
            );
            let Some((anchor_id, anchor_bounds)) = anchor else {
                continue;
            };
            // A parent panel can move a nested anchor. Compare after earlier
            // placements have settled, using the anchor's current world bounds.
            let intrinsic_size = match previous {
                Some(p) if p.anchor == anchor_id && p.anchor_bounds == anchor_bounds => {
                    self.popup_placements.push(p);
                    continue;
                }
                p => p.map(|p| p.intrinsic_size),
            };
            let mut anchor = anchor_bounds;
            let Some(panel) = engine
                .node(root)
                .unwrap()
                .children
                .iter()
                .find(|e| engine.node(**e).is_some_and(|n| n.kind == Kind::Dialog))
            else {
                continue;
            };
            let id = self.nodes[panel].id;
            let rect = self.placed[self.placed_indices[&id]].rect;
            let panel_style = engine.node(*panel).unwrap().style;
            let fit_select =
                panel_style.role == Some(plico::WidgetRole::ListBox) && panel_style.width.is_none();
            let overlay = engine.node(root).unwrap().style;
            let [horizontal_edge, vertical_edge] = edges(overlay.layout, viewport);
            let intrinsic_size = intrinsic_size.unwrap_or([rect[2] - rect[0], rect[3] - rect[1]]);
            let [mut panel_width, panel_height] = intrinsic_size;
            if fit_select {
                panel_width = panel_width
                    .max(anchor[2] - anchor[0])
                    .min(viewport[0] - 2. * horizontal_edge);
            }
            if let Some([dx, dy]) = overlay.layout.popup_point {
                let [x, y] = [anchor[0] + dx, anchor[1] + dy];
                anchor = [x, y, x, y];
            }
            let liquid = overlay.liquid_popup;
            let centered = overlay.popup_over_anchor;
            let gap = overlay.layout.popup_gap.unwrap_or_else(|| {
                if liquid {
                    12.
                } else if panel_style.role == Some(plico::WidgetRole::ListBox)
                    && !engine.node(root).unwrap().style.popup_keeps_focus
                {
                    panel_style.padding
                } else {
                    6.
                }
            });
            // As in MyGO ui/layout.go (MIT, d8286ea9), constrain the panel
            // itself even when an inner child owns scrolling.
            let top = vertical_edge;
            let bottom = height - vertical_edge;
            let upper_attachment = (anchor[1] - gap).clamp(top, bottom);
            let lower_attachment = (anchor[3] + gap).clamp(top, bottom);
            let below = bottom - lower_attachment;
            let above = upper_attachment - top;
            let mut flip = !centered && panel_height > below && above > below;
            let available = if centered {
                bottom - top
            } else if flip {
                above
            } else {
                below
            };
            let align_center = centered
                || liquid
                    && engine.node(*panel).unwrap().style.role == Some(plico::WidgetRole::Menu);
            let rtl = engine
                .node(self.reverse[&anchor_id])
                .unwrap()
                .style
                .layout
                .direction
                == plico::Direction::Rtl
                || overlay.layout.direction == plico::Direction::Rtl;
            let x = (if align_center {
                (anchor[0] + anchor[2] - panel_width) * 0.5
            } else if rtl {
                anchor[2] - panel_width
            } else {
                anchor[0]
            })
            .clamp(
                horizontal_edge,
                (width - horizontal_edge - panel_width).max(horizontal_edge),
            );
            let shown_height = panel_height.min(available);
            let y = if centered {
                ((anchor[1] + anchor[3] - shown_height) * 0.5).clamp(top, bottom - shown_height)
            } else if flip {
                upper_attachment - shown_height
            } else {
                lower_attachment
            };
            let mut style = self.tree.style(id).unwrap().clone();
            let mut origin = [0.5; 2];
            let (x, y, available) = if let Some([target, panel]) = overlay.layout.popup_attachment {
                let direction = if rtl {
                    plico::Direction::Rtl
                } else {
                    plico::Direction::Ltr
                };
                let [ax, ay] = target.fractions(direction);
                let [px, py] = panel.fractions(direction);
                let inline = place_axis(
                    [anchor[0], anchor[2]],
                    [ax, px],
                    panel_width,
                    gap,
                    [horizontal_edge, viewport[0] - horizontal_edge],
                );
                style.max_size.width = length(
                    inline
                        .available
                        .min(panel_style.max_width.unwrap_or(f32::MAX)),
                );
                // A side attachment may force wrapping. Measure at that width
                // before fitting the panel's vertical position.
                let panel_height = if panel_width > inline.available {
                    panel_width = inline.available;
                    style.max_size.height =
                        length(panel_style.max_height.unwrap_or(f32::MAX).min(bottom - top));
                    if self.set_popup_layout_style(id, style.clone())
                        || self.tree.dirty(id).unwrap()
                    {
                        self.relayout_popovers(engine, tcx, width, height, &mut anchors);
                        fresh_projection = true;
                    }
                    let measured = self.placed[self.placed_indices[&id]].rect;
                    measured[3] - measured[1]
                } else {
                    panel_height
                };
                let block = place_axis(
                    [anchor[1], anchor[3]],
                    [ay, py],
                    panel_height,
                    gap,
                    [top, bottom],
                );
                flip = block.flipped;
                if overlay.layout.popup_attached_origin {
                    origin = [inline.origin, block.origin];
                }
                (inline.start, block.start, block.available)
            } else if overlay.layout.popup_after_anchor || overlay.layout.popup_point.is_some() {
                let (x, available_width) = side_attachment(
                    anchor,
                    panel_width,
                    gap,
                    horizontal_edge,
                    width - horizontal_edge,
                    rtl,
                );
                style.max_size.width = length(available_width);
                panel_width = panel_width.min(available_width);
                if overlay.layout.popup_after_anchor {
                    let available_height = bottom - top;
                    (
                        x,
                        anchor[1].clamp(top, bottom - panel_height.min(available_height)),
                        available_height,
                    )
                } else {
                    (x, y, available)
                }
            } else {
                (x, y, available)
            };
            if fit_select {
                style.size.width = length(panel_width);
            }
            style.inset.left = length(x);
            style.inset.top = length(y);
            style.max_size.height = length(
                available.min(
                    engine
                        .node(*panel)
                        .unwrap()
                        .style
                        .max_height
                        .unwrap_or(f32::MAX),
                ),
            );
            let mut placement_changed = self.set_popup_layout_style(id, style);
            let paint = self.tree.get_node_context_mut(id).unwrap();
            let origin = origin.map(|value| IrLength::Percent { value });
            if paint.transform_origin != origin {
                paint.transform_origin = origin;
                self.scene_dirty_nodes.insert(id);
                placement_changed = true;
            }
            let children = &engine.node(*panel).unwrap().children;
            let face = children
                .iter()
                .copied()
                .find(|node| engine.node(*node).is_some_and(|n| n.kind == Kind::Shader));
            let content = children
                .iter()
                .find(|node| engine.node(**node).is_some_and(|n| n.kind == Kind::Column))
                .map(|node| self.nodes[node].id);
            // A glass portal can paint a transient neck between the measured
            // anchor and panel. Keep it aligned when the panel flips or clamps.
            if let Some(bridge) = engine
                .node(root)
                .unwrap()
                .children
                .iter()
                .find(|e| engine.node(**e).is_some_and(|n| n.kind == Kind::Shader))
            {
                let bridge_id = self.nodes[bridge].id;
                let mut bridge_style = self.tree.style(bridge_id).unwrap().clone();
                let left = anchor[0].max(x);
                let right = anchor[2].min(x + panel_width);
                let bridge_width = (right - left).clamp(0., 72.);
                let edge = if flip { anchor[1] - gap } else { anchor[3] };
                bridge_style.inset.left = length((left + right - bridge_width) * 0.5);
                bridge_style.inset.top = length(edge - 2.);
                bridge_style.size.width = length(bridge_width);
                bridge_style.size.height = length(gap + 4.);
                placement_changed |= self.set_popup_layout_style(bridge_id, bridge_style);
            }
            // Without a fresh projection the placed clip may still hold the
            // previous animation pose. Capture the resting clip after layout.
            let resting_content = fresh_projection
                || !(overlay.popup_motion || self.popup_motions.contains_key(&root));
            let content = if !placement_changed && resting_content {
                content.and_then(|id| self.popup_content(id))
            } else if independent_anchors.is_some()
                || single_scroll
                    && retained_placement
                    && resting_content
                    && self.reverse.get(&anchor_id).is_some_and(|&entity| {
                        !std::iter::successors(Some(entity), |&e| engine.parent(e))
                            .any(|e| e == root)
                    })
            {
                deferred_portals.push(self.nodes[&root].id);
                if let Some(id) = content {
                    deferred_content.push((self.popup_placements.len(), id));
                }
                None
            } else {
                self.relayout_popovers(engine, tcx, width, height, &mut anchors);
                fresh_projection = true;
                content.and_then(|id| self.popup_content(id))
            };
            self.popup_placements.push(PopupPlacement {
                root,
                anchor: anchor_id,
                anchor_bounds,
                panel: id,
                intrinsic_size,
                face,
                content,
                flip,
            });
        }
        if !deferred_portals.is_empty() {
            self.relayout_independent_popovers(
                engine,
                tcx,
                viewport,
                &deferred_portals,
                fresh_projection || single_scroll,
                single_scroll,
            );
            for (index, id) in deferred_content {
                self.popup_placements[index].content = self.popup_content(id);
            }
        }
    }

    fn popup_content(&self, id: NodeId) -> Option<PopupContent> {
        let node = &self.placed[*self.placed_indices.get(&id)?];
        Some(PopupContent {
            id,
            clip: node.own_clip,
            radii: node.own_clip_radii,
        })
    }

    pub(super) fn present_popovers(&mut self, engine: &Engine) {
        self.effect_poses.clear();
        self.popup_motion_owners.clear();
        self.popup_motions.retain(|entity, _| {
            engine.node(*entity).is_some_and(|popup| {
                popup.style.popup_motion || popup.style.liquid_popup && popup.style.modal_open
            })
        });
        let mut changed = Vec::new();
        let mut paint_poses = Vec::new();
        for placement in &self.popup_placements {
            let Some(popup) = engine.node(placement.root) else {
                continue;
            };
            let popup_style = popup.style;
            let centered = popup_style.popup_over_anchor;
            if !popup_style.popup_motion {
                if popup_style.liquid_popup && popup_style.modal_open {
                    // The opaque/reduced-motion fallback is already visible at
                    // its destination. Switching back to glass must keep that pose.
                    self.popup_motions.insert(
                        placement.root,
                        PopupMotion::open_at_rest(centered, engine.time().now),
                    );
                }
                continue;
            }
            let Some(face) = placement.face else {
                continue;
            };
            let Some(anchor) = self.visual_bounds(placement.anchor) else {
                continue;
            };
            let Some(&index) = self.placed_indices.get(&placement.panel) else {
                continue;
            };
            let panel = &self.placed[index];
            let radius = panel.paint.border_radii.max();
            let [x, y, right, bottom] = panel.rect;
            let panel_width = right - x;
            let shown_height = bottom - y;
            let flip = placement.flip;
            let motion = self
                .popup_motions
                .entry(placement.root)
                .or_insert_with(|| PopupMotion::new(centered));
            if centered != matches!(motion, PopupMotion::Morph(_)) {
                *motion = PopupMotion::new(centered);
            }
            if motion.sample(engine.time().now, popup_style.modal_open) {
                self.popup_motion_owners.push(placement.root);
                self.popup_motion_owners
                    .extend(self.reverse.get(&placement.anchor).copied());
                self.popup_motion_owners
                    .extend(self.reverse.get(&placement.panel).copied());
            }
            if let PopupMotion::Morph(morph) = motion {
                let [lead, cross, calm, throw, carry] = morph.frame(
                    self.reverse
                        .get(&placement.panel)
                        .and_then(|entity| engine.node(*entity))
                        .is_some_and(|panel| panel.style.role == Some(plico::WidgetRole::Menu)),
                );
                if let Some(&anchor_entity) = self.reverse.get(&placement.anchor)
                    && let Some(trigger) = engine.node(anchor_entity)
                {
                    let label_opacity = 1. - smoothstep(0., 0.02, lead);
                    for &child_entity in trigger.children {
                        let Some(child) = engine.node(child_entity) else {
                            continue;
                        };
                        let opacity = if child.kind == Kind::Shader {
                            f32::from(lead <= 0.)
                        } else {
                            label_opacity
                        };
                        paint_poses.push((self.nodes[&child_entity].id, opacity, throw));
                    }
                }
                let anchor_size = [anchor[2] - anchor[0], anchor[3] - anchor[1]];
                let panel_size = [panel_width, shown_height];
                let panel_center = [x + panel_width * 0.5, y + shown_height * 0.5];
                let anchor_center = [(anchor[0] + anchor[2]) * 0.5, (anchor[1] + anchor[3]) * 0.5];
                let tall = (panel_size[1] - anchor_size[1]).abs()
                    >= (panel_size[0] - anchor_size[0]).abs();
                let [fx, fy] = if tall { [cross, lead] } else { [lead, cross] };
                let lerp = |a, b, mix| a + (b - a) * mix;
                let size = [
                    lerp(anchor_size[0], panel_size[0], fx).max(2.),
                    lerp(anchor_size[1], panel_size[1], fy).max(2.),
                ];
                let center = [
                    lerp(anchor_center[0], panel_center[0], fx),
                    lerp(anchor_center[1] + throw, panel_center[1], fy) + carry,
                ];
                let round = size[0].min(size[1]) * 0.5;
                let t = ((calm - 0.3) / 0.7).clamp(0., 1.);
                let radius = lerp(round, radius.min(round), t * t * (3. - 2. * t));
                let [cx, cy] = center;
                let [hx, hy] = [size[0] * 0.5, size[1] * 0.5];
                // The shared uniform keeps the Select slice selector at zero.
                let mut geometry = [0.; 12];
                geometry[8] = radius;
                self.effect_poses.insert(
                    face,
                    SurfacePose {
                        bounds: Some([cx - hx, cy - hy, cx + hx, cy + hy]),
                        popup_geometry: Some(geometry),
                        popup_optics: Some(PopupOptics::Morph {
                            frost: smoothstep(0., 0.05, calm),
                            visible: lead > 0.,
                        }),
                    },
                );
                if let Some(content) = &placement.content
                    && let Some(&index) = self.placed_indices.get(&content.id)
                {
                    let scale = ((size[0] / panel_width.max(1.))
                        * (size[1] / shown_height.max(1.)))
                    .sqrt()
                    .clamp(0.1, 1.5);
                    let dx = cx - panel_center[0];
                    let dy = cy - panel_center[1];
                    let node = &mut self.placed[index];
                    let transform = (scale != 1. || dx != 0. || dy != 0.)
                        .then_some([scale, 0., 0., scale, dx, dy]);
                    let (clip, radii) = if transform.is_some() {
                        let [cx, cy] = rect_center(node.rect);
                        let hx = hx / scale;
                        let hy = hy / scale;
                        (
                            Some([cx - hx, cy - hy, cx + hx, cy + hy]),
                            CornerRadii::uniform(radius / scale),
                        )
                    } else {
                        (content.clip, content.radii)
                    };
                    let blur = 5.5 * (1. - smoothstep(0., 1., calm));
                    // Shape native paragraphs at their settled density. Reflowing
                    // at the live scale can change line breaks through hinting.
                    let raster_correction = scale.recip();
                    let paint_changed = node.paint.opacity != morph.content
                        || node.paint.foreground_blur != blur
                        || node.paint.raster_scale_correction != raster_correction;
                    node.paint.opacity = morph.content;
                    node.paint.foreground_blur = blur;
                    node.paint.raster_scale_correction = raster_correction;
                    if apply_content_pose(node, transform, clip, radii) || paint_changed {
                        let id = node.node_id;
                        changed.push(id);
                    }
                }
                continue;
            }
            let leading = if flip { y + shown_height } else { y };
            if let PopupMotion::List(list) = motion {
                let [opening, tension, reveal] = list.frame();
                // The joined glass shader owns the moving shadow. Fade in the
                // detached panel's elevation as the joined silhouette settles.
                let shadow_alpha = ((opening - 0.93) / 0.07).clamp(0., 1.);
                let mut shadows = self
                    .tree
                    .get_node_context(placement.panel)
                    .unwrap()
                    .shadows
                    .clone();
                for shadow in &mut shadows {
                    shadow.color.components[3] *= shadow_alpha;
                }
                let panel = &mut self.placed[index];
                if panel.paint.shadows != shadows {
                    panel.paint.shadows = shadows;
                    self.scene_dirty_nodes.insert(placement.panel);
                    self.stats.paint_writes += 1;
                }

                if let Some(content) = &placement.content
                    && let Some(&entity) = self.reverse.get(&content.id)
                    && let Some(viewport) = engine.node(entity)
                {
                    let items = viewport.children.iter().copied().filter(|&child| {
                        engine.node(child).is_some_and(|child| {
                            matches!(
                                child.style.role,
                                Some(
                                    plico::WidgetRole::Option
                                        | plico::WidgetRole::MenuItem
                                        | plico::WidgetRole::MenuItemCheckBox
                                        | plico::WidgetRole::MenuItemRadio
                                        | plico::WidgetRole::Separator
                                )
                            )
                        })
                    });
                    for (index, child) in items.enumerate() {
                        let entered = ((reveal - index as f32 * 0.06) / 0.22).clamp(0., 1.);
                        paint_poses.push((self.nodes[&child].id, entered, 6. * (1. - entered)));
                    }
                }
                let direction = if flip { -1. } else { 1. };
                let edge = if flip { anchor[1] } else { anchor[3] };
                let far = leading + direction * shown_height;
                let anchor_width = anchor[2] - anchor[0];
                let anchor_mid = (anchor[0] + anchor[2]) * 0.5;
                let center = anchor_mid + (x + panel_width * 0.5 - anchor_mid) * opening;
                let (top, morph_width, morph_height) = {
                    let near_progress = (opening / 0.3).clamp(0., 1.);
                    let ease = near_progress * near_progress * (3. - 2. * near_progress);
                    let near_start = edge - direction * 6.;
                    let leading =
                        near_start + (leading - direction * 11. * tension - near_start) * ease;
                    let far_start = edge - direction;
                    let trailing = far_start + (far - far_start) * opening;
                    (
                        leading.min(trailing),
                        0.6 * anchor_width + (panel_width - 0.6 * anchor_width) * opening,
                        (trailing - leading).abs().max(1.),
                    )
                };
                let left = center - morph_width * 0.5;
                let pose = self.effect_poses.entry(face).or_default();
                pose.bounds = Some([left, top, left + morph_width, top + morph_height]);
                pose.popup_optics = Some(PopupOptics::List {
                    opening,
                    radius: radius * (1. + 0.8 * tension),
                });

                if opening < 1.
                    && let Some(&anchor_entity) = self.reverse.get(&placement.anchor)
                    && let Some(trigger_face) = engine.node(anchor_entity).and_then(|anchor| {
                        anchor.children.iter().find(|node| {
                            engine.node(**node).is_some_and(|n| n.kind == Kind::Shader)
                        })
                    })
                {
                    let trigger = [anchor_mid, (anchor[1] + anchor[3]) * 0.5];
                    let panel = [center, top + morph_height * 0.5];
                    let reach = (direction * (if flip { top } else { top + morph_height } - edge)
                        / 90.)
                        .clamp(0., 1.);
                    let softness = 50. * tension * reach * reach * (3. - 2. * reach);
                    let neck = anchor_width * (0.2 + 0.4 * tension);
                    let radius = (24. * (1. + 0.8 * tension))
                        .min(morph_height * 0.5)
                        .min(morph_width * 0.5);
                    for (entity, origin, half) in [
                        (*trigger_face, trigger, -direction),
                        (face, panel, direction),
                    ] {
                        self.effect_poses.entry(entity).or_default().popup_geometry = Some([
                            trigger[0] - origin[0],
                            trigger[1] - origin[1],
                            anchor_width,
                            anchor[3] - anchor[1],
                            panel[0] - origin[0],
                            panel[1] - origin[1],
                            morph_width,
                            morph_height,
                            radius,
                            softness,
                            neck,
                            half,
                        ]);
                    }
                }
            }
        }
        let previous = std::mem::take(&mut self.popup_painted);
        for (id, opacity, dy) in paint_poses {
            self.popup_painted.insert(id);
            if self.project_overlay_child(id, opacity, [0., dy]) {
                changed.push(id);
            }
        }
        for id in previous {
            if !self.popup_painted.contains(&id) && self.project_overlay_child(id, 1., [0.; 2]) {
                changed.push(id);
            }
        }
        for id in changed {
            self.scene_dirty_nodes.insert(id);
            self.hit.get_mut().invalidate_bounds();
            self.stats.changes |= plico::Changes::TRANSFORM | plico::Changes::HIT_TEST;
            self.update_presentation_subtree(id);
        }
    }

    pub(super) fn project_overlay_child(
        &mut self,
        id: NodeId,
        opacity: f32,
        translation: [f32; 2],
    ) -> bool {
        let Some(&index) = self.placed_indices.get(&id) else {
            return false;
        };
        let declared = self.tree.get_node_context(id).unwrap();
        let opacity = declared.opacity * opacity;
        let translated = translation != [0.; 2];
        let transform = if !translated {
            declared.runtime_transform
        } else {
            let mut transform = declared
                .runtime_transform
                .unwrap_or([1., 0., 0., 1., 0., 0.]);
            transform[4] += translation[0];
            transform[5] += translation[1];
            Some(transform)
        };
        let motion_transform = match declared.motion_transform {
            MotionTransform::None if translated => MotionTransform::RestingTranslation(
                declared.runtime_transform.map_or([0.; 2], |m| [m[4], m[5]]),
            ),
            motion => motion,
        };
        let paint = &mut self.placed[index].paint;
        if paint.opacity == opacity
            && paint.runtime_transform == transform
            && paint.motion_transform == motion_transform
        {
            return false;
        }
        paint.opacity = opacity;
        paint.runtime_transform = transform;
        paint.motion_transform = motion_transform;
        true
    }

    // Taffy clears the node's and its ancestors' caches on every style write.
    fn set_popup_layout_style(&mut self, id: NodeId, style: taffy::Style) -> bool {
        if self.tree.style(id).unwrap() == &style {
            return false;
        }
        self.tree.set_style(id, style).unwrap();
        true
    }

    fn relayout_popovers(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        width: f32,
        height: f32,
        anchors: &mut Option<VisibleAnchors>,
    ) {
        let root = self.nodes[&engine.root()].id;
        self.compute_engine_layout(engine, tcx, [width, height]);
        self.stats.layout_runs += 1;
        let composed = self.rebuild_placed(root);
        self.update_presentation(composed, false);
        if let Some(anchors) = anchors {
            anchors.clear();
        }
    }

    fn relayout_independent_popovers(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        viewport: [f32; 2],
        portals: &[NodeId],
        fresh_projection: bool,
        single_scroll: bool,
    ) {
        let root = self.nodes[&engine.root()].id;
        let root_layout = self.tree.layout(root).ok().copied();
        let previous = fresh_projection.then(|| {
            portals
                .iter()
                .map(|&id| {
                    (self.tree.parent(id) == Some(root)
                        && self.tree.style(id).ok()?.position == Position::Absolute)
                        .then_some((id, *self.tree.layout(id).ok()?))
                })
                .collect::<Option<Vec<_>>>()
        });
        if single_scroll
            && self.can_patch_popup_portals()
            && let Some(Some(previous)) = previous.as_ref()
            && let [(portal, old)] = previous.as_slice()
            && self.compute_viewport_portal_layout(engine, tcx, root, *portal, viewport, old)
            && self.patch_popup_portals(root, previous).is_some()
        {
            return;
        }
        self.compute_engine_layout(engine, tcx, viewport);
        self.stats.layout_runs += 1;
        // Absolute viewport portals cannot displace their siblings. If their
        // overflow changed the root's geometry, project its whole tree.
        if root_layout.as_ref() == self.tree.layout(root).ok()
            && let Some(Some(previous)) = previous
            && self.patch_popup_portals(root, &previous).is_some()
        {
            return;
        }
        let composed = self.rebuild_placed(root);
        self.update_presentation(composed, false);
    }

    fn compute_viewport_portal_layout(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        root: NodeId,
        portal: NodeId,
        viewport: [f32; 2],
        previous: &taffy::Layout,
    ) -> bool {
        let root_layout = self.tree.unrounded_layout(root);
        if root_layout.location != taffy::Point::ZERO
            || root_layout.border != Rect::ZERO
            || root_layout.padding != Rect::ZERO
            || root_layout.scrollbar_size != taffy::Size::ZERO
            || previous.location != taffy::Point::ZERO
            || previous.size != root_layout.size
            || [root_layout.size.width, root_layout.size.height] != viewport
        {
            return false;
        }
        // Fixed descendants are positioned by the window rather than the portal.
        if self.portal_has_fixed_descendants(portal) {
            return false;
        }
        let previous_unrounded = *self.tree.unrounded_layout(portal);
        if !popup_overflow_fits_viewport(previous_unrounded, viewport) {
            return false;
        }
        self.compute_engine_layout_at(engine, tcx, portal, viewport);
        self.stats.layout_runs += 1;
        self.stats.portal_layout_runs += 1;
        let next = *self.tree.unrounded_layout(portal);
        // Overflow inside the portal's viewport-sized border box cannot move
        // its siblings or enlarge the window's own overflow. Painter order
        // comes from the retained tree; Taffy sets an independent root's order to zero.
        popup_overflow_fits_viewport(next, viewport)
            && previous_unrounded
                == taffy::Layout {
                    order: previous_unrounded.order,
                    scrollable_overflow_rect: previous_unrounded.scrollable_overflow_rect,
                    ..next
                }
    }

    fn portal_has_fixed_descendants(&self, portal: NodeId) -> bool {
        self.tree.child_ids(portal).any(|child| {
            self.tree
                .style(child)
                .is_ok_and(|style| style.position == Position::Fixed)
                || self.portal_has_fixed_descendants(child)
        })
    }
}

fn popup_overflow_fits_viewport(layout: taffy::Layout, [width, height]: [f32; 2]) -> bool {
    let overflow = layout.scrollable_overflow_rect.rect();
    overflow.left >= 0.
        && overflow.top >= 0.
        && overflow.right <= width
        && overflow.bottom <= height
}

fn rect_center([left, top, right, bottom]: [f32; 4]) -> [f32; 2] {
    [(left + right) * 0.5, (top + bottom) * 0.5]
}

fn apply_content_pose(
    node: &mut PlacedNode,
    transform: Option<[f32; 6]>,
    clip: Option<[f32; 4]>,
    radii: CornerRadii,
) -> bool {
    if node.paint.runtime_transform == transform
        && node.own_clip == clip
        && node.own_clip_radii == radii
    {
        return false;
    }
    node.paint.runtime_transform = transform;
    node.own_clip = clip;
    node.own_clip_radius = radii.max();
    node.own_clip_radii = radii;
    true
}
