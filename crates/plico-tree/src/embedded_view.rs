//! Project platform views in the same order and coordinates used to paint.
use std::collections::HashMap;

use kurbo::{Point, Rect};
use plico::EmbeddedViewKey;
use plico_renderer::platform::EmbeddedViewPlacement;

use crate::{DirtyFlags, NodeId, Size, Widget, tree::TreeInner, widgets::web_view::WebViewWidget};

#[derive(Default)]
pub(crate) struct EmbeddedViews {
    pub(crate) images: HashMap<EmbeddedViewKey, peniko::ImageData>,
    pub(crate) registered: Vec<EmbeddedViewKey>,
    pub(crate) tab_stops: Vec<EmbeddedViewKey>,
    pub(crate) placements: Vec<EmbeddedViewPlacement>,
    pub(crate) openings: HashMap<NodeId, Rect>,
}

#[derive(Clone, Copy)]
struct Region {
    id: NodeId,
    clip: Rect,
    covers: bool,
    modal_allows: bool,
}

impl TreeInner {
    pub(crate) fn web_view_widget(&self, id: NodeId) -> Option<&WebViewWidget> {
        self.get_pod(id)?.widget.as_deref()?.as_any().downcast_ref()
    }

    pub(crate) fn sync_embedded_views(&mut self, viewport: Size) {
        if self.embedded_views.registered.is_empty() && self.embedded_views.openings.is_empty() {
            return;
        }
        let mut openings = HashMap::new();
        let mut placements = Vec::<EmbeddedViewPlacement>::new();
        if !self.embedded_views.registered.is_empty() {
            let viewport = Rect::from_origin_size(
                Point::ZERO,
                (f64::from(viewport.width), f64::from(viewport.height)),
            );
            let modal = self
                .overlays
                .iter()
                .rev()
                .copied()
                .find(|&id| self.pod(id).widget.as_deref().is_some_and(Widget::is_modal));
            let mut regions = Vec::new();
            self.embedded_regions(self.root, viewport, modal, modal.is_none(), &mut regions);
            for &id in &self.overlays {
                self.embedded_regions(id, viewport, modal, modal.is_none(), &mut regions);
            }
            for (index, region) in regions.iter().enumerate() {
                let Some(view) = self.web_view_widget(region.id) else {
                    continue;
                };
                if !self.embedded_views.registered.contains(&view.view)
                    || placements
                        .iter()
                        .any(|placement| placement.key == view.view)
                    || view.style.opacity <= 0.
                {
                    continue;
                }

                let bounds = self.pod(region.id).world_rect;
                let content = view.content_rect(bounds);
                let snap = |edge: f64| (edge * self.device_scale).round() / self.device_scale;
                let frame = Rect::new(
                    snap(content.x0),
                    snap(content.y0),
                    snap(content.x1),
                    snap(content.y1),
                );
                if frame.width() <= 0. || frame.height() <= 0. {
                    continue;
                }
                let clip = frame.intersect(region.clip);
                if clip.is_zero_area() {
                    continue;
                }
                let interactive = region.modal_allows && !view.style.disabled;
                let mut covers = Vec::<Rect>::new();
                if interactive {
                    for above in &regions[index + 1..] {
                        if above.covers {
                            let bounds = above.clip.intersect(clip);
                            if !bounds.is_zero_area()
                                && !covers.iter().any(|cover| cover.contains_rect(bounds))
                            {
                                covers.push(bounds);
                            }
                        }
                    }
                }
                let (tl, tr, br, bl) = view.content_radii(frame).as_f64_tuple();
                openings.insert(region.id, frame - bounds.origin().to_vec2());
                placements.push(EmbeddedViewPlacement {
                    key: view.view,
                    frame: edges(frame),
                    clip: edges(clip),
                    layout_size: [frame.width(), frame.height()],
                    radii: [tl, tr, br, bl],
                    corner_smoothing: view.style.corner_smoothing,
                    covers: covers.into_iter().map(edges).collect(),
                    opacity: view.style.opacity.clamp(0., 1.),
                    interactive,
                });
            }
        }

        let old = std::mem::replace(&mut self.embedded_views.openings, openings);
        let changed = old
            .keys()
            .chain(self.embedded_views.openings.keys())
            .copied()
            .filter(|id| old.get(id) != self.embedded_views.openings.get(id))
            .collect::<Vec<_>>();
        for id in changed {
            if self.get_pod(id).is_some() {
                self.mark_dirty(id, DirtyFlags::PAINT);
            }
        }
        self.embedded_views.placements = placements;
    }

    fn embedded_regions(
        &self,
        id: NodeId,
        clip: Rect,
        modal: Option<NodeId>,
        modal_allows: bool,
        regions: &mut Vec<Region>,
    ) {
        let pod = self.pod(id);
        let Some(widget) = pod.widget.as_deref() else {
            return;
        };
        let bounds = pod.world_rect.intersect(clip);
        let modal_allows = modal_allows || modal == Some(id);
        let covers = modal_allows && widget.covers_embedded_view();
        if !bounds.is_zero_area() && (covers || self.web_view_widget(id).is_some()) {
            regions.push(Region {
                id,
                clip: bounds,
                covers,
                modal_allows,
            });
        }
        let child_clip = if widget.clips_children() {
            bounds
        } else {
            clip
        };
        if child_clip.is_zero_area() {
            return;
        }
        for &(_, child) in &pod.children {
            if !self
                .pod(child)
                .widget
                .as_deref()
                .is_some_and(Widget::is_overlay)
            {
                self.embedded_regions(child, child_clip, modal, modal_allows, regions);
            }
        }
    }
}

fn edges(rect: Rect) -> [f64; 4] {
    [rect.x0, rect.y0, rect.x1, rect.y1]
}
