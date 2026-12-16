//! Cross-parent geometry handoff (MyGO ui/transition.go Match).
//! Remember the last presented bounds and face. Never retain an old widget or texture.
use super::{
    Affine, DirtyFlags, FxHashMap, Key, NodeId, Rect, Scene, TextContext, Theme, TreeInner,
};

use crate::widgets::{FaceFlight, FlexWidget, MatchFace};

#[derive(Default)]
pub(crate) struct Matches {
    pub(crate) bindings: FxHashMap<NodeId, Key>,
    next: FxHashMap<Key, Option<(NodeId, Rect, MatchFace)>>,
    pub(super) previous: FxHashMap<Key, Option<(NodeId, Rect, MatchFace)>>,
    pub(crate) faces: FxHashMap<NodeId, FaceFlight>,
    pub(super) flying: Vec<NodeId>,
}

impl Matches {
    pub(super) fn remove(&mut self, id: NodeId) {
        self.bindings.remove(&id);
        self.faces.remove(&id);
        self.flying.retain(|node| *node != id);
    }
}

impl TreeInner {
    pub(super) fn match_source(&self, id: NodeId) -> Option<Rect> {
        let key = self.matches.bindings.get(&id)?;
        let (source, rect, _) = self.matches.previous.get(key).copied().flatten()?;
        if source == id || self.matches.bindings.get(&source) == Some(key) {
            return None;
        }
        Some(rect)
    }

    pub(super) fn prepare_matches(&mut self, theme: &Theme) {
        if self.matches.bindings.is_empty()
            && self.matches.previous.is_empty()
            && self.matches.faces.is_empty()
        {
            return;
        }
        let instant = self.layout_instant || self.display_preferences.reduce_motion;
        let mut faces = std::mem::take(&mut self.matches.faces);
        faces.retain(|&id, _| self.matches.bindings.contains_key(&id));
        let mut repaint = Vec::new();
        let mut previous = std::mem::take(&mut self.matches.next);
        previous.clear();
        for (&id, &key) in &self.matches.bindings {
            let rect = self.pod(id).world_rect;
            if !self.layout_hidden(id) && rect.area() > 0. && rect.is_finite() {
                let pod = self.pod(id);
                let Some(flex) = pod
                    .widget
                    .as_deref()
                    .and_then(|w| w.as_any().downcast_ref::<FlexWidget>())
                else {
                    continue;
                };
                let target = MatchFace::from(*flex.box_style());
                if !instant
                    && self.match_source(id).is_some()
                    && let Some(Some((_, _, from))) = self.matches.previous.get(&key)
                    && *from != target
                    && let Some(motion) = &pod.layout_motion
                {
                    faces.insert(
                        id,
                        FaceFlight::new(*from, motion.animation, self.event_time),
                    );
                }
                let mut face = target;
                if let Some(track) = faces.get_mut(&id) {
                    repaint.push(id);
                    if instant || !track.sample(self.event_time, theme, target) {
                        faces.remove(&id);
                    } else {
                        face = track.current;
                    }
                }
                // Ambiguous matches never become sources.
                previous
                    .entry(key)
                    .and_modify(|v| *v = None)
                    .or_insert(Some((id, rect, face)));
            }
        }
        faces.retain(|&id, _| !self.layout_hidden(id) && self.pod(id).world_rect.area() > 0.);
        self.matches.faces = faces;
        for id in repaint {
            self.mark_dirty(id, DirtyFlags::PAINT);
        }
        self.matches.next = std::mem::replace(&mut self.matches.previous, previous);
        let mut flying = std::mem::take(&mut self.matches.flying);
        flying.retain(|&id| {
            let keep = self.layout_active.contains(&id)
                && self.matches.bindings.contains_key(&id)
                && !self.layout_hidden(id);
            if !keep && let Some(parent) = self.pod(id).parent {
                self.mark_dirty(parent, DirtyFlags::PAINT);
            }
            keep
        });
        self.matches.flying = flying;
    }

    pub(super) fn paint_matches(
        &mut self,
        device: Affine,
        scene: &mut Scene,
        text: &mut TextContext,
        theme: &Theme,
    ) {
        if self.matches.flying.is_empty() {
            return;
        }
        for index in 0..self.matches.flying.len() {
            let id = self.matches.flying[index];
            let pod = self.pod(id);
            let rect = pod.world_rect;
            if pod.world_scale <= 0. || rect.area() <= 0. {
                continue;
            }
            let world = Affine::translate(rect.origin().to_vec2()) * Affine::scale(pod.world_scale);
            let parent = device * world * pod.placement().inverse();
            scene.push_clip_layer(device, &rect);
            self.paint_node_direct(id, parent, scene, text, theme);
            scene.pop_layer();
        }
    }
}
