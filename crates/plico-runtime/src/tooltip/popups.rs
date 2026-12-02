//! MyGO ui/tooltip.go (MIT, 74c3f26d): suppress an opener's hint across popup dismissal.
use super::*;

pub(super) struct PopupTip {
    root: Entity,
    token: u64,
    anchor: Option<Entity>,
    pub(super) owner: Option<Entity>,
}

impl Adapter {
    pub(crate) fn native_menu_opened(
        &mut self,
        id: plico_renderer::platform::EffectId,
        owner: Entity,
    ) {
        self.tips.native_menu = Some((id, owner));
        self.tips.dirty = true;
    }

    pub(crate) fn native_menu_closed(&mut self, id: plico_renderer::platform::EffectId) {
        if self
            .tips
            .native_menu
            .is_some_and(|(active, _)| id == active)
        {
            self.tips.native_menu = None;
            self.tips.dirty = true;
        }
    }

    pub(super) fn sync_popup_tooltips(
        &mut self,
        engine: &Engine,
        hover: Option<Target>,
        focus: Option<Target>,
    ) {
        let mut tips = std::mem::take(&mut self.tips.popup_tips);
        tips.retain(|tip| {
            self.tips
                .open_tooltip_popups
                .contains(&(tip.root, tip.token))
                || tip.owner.is_some_and(|owner| {
                    let target = Some(Target::Node(owner));
                    focus == target || hover == target
                    // A closing portal may still cover its opener in the paint list.
                    || self.tips.pointer.is_some_and(|point| self.backend_id(owner)
                        .is_some_and(|id| self.visual_contains(id, point.x, point.y)))
                })
        });
        for &(root, token) in &self.tips.open_tooltip_popups {
            let existing = tips
                .iter_mut()
                .find(|tip| tip.root == root && tip.token == token);
            let fresh = existing.is_none();
            let tip = if let Some(existing) = existing {
                existing
            } else {
                tips.push(PopupTip {
                    root,
                    token,
                    anchor: None,
                    owner: None,
                });
                tips.last_mut().unwrap()
            };
            // Cache the anchor even if it has no tooltip. Only a new popup or a
            // changed anchor needs to resolve the token across the declaration tree.
            if fresh
                || tip.anchor.is_none() && self.stats.created > 0
                || tip.anchor.is_some_and(|anchor| {
                    engine
                        .node(anchor)
                        .is_none_or(|n| n.style.anchor_id != Some(token))
                })
            {
                tip.anchor = modal::find_anchor(engine, engine.root(), token);
            }
            tip.owner =
                std::iter::successors(tip.anchor, |&node| engine.parent(node)).find(|&node| {
                    engine.node(node).is_some_and(|n| n.style.component_tooltip)
                        || engine.tooltip_text(node).is_some()
                });
        }
        self.tips.popup_tips = tips;
    }
}
