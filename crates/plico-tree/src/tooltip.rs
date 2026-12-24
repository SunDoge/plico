//! Window-level tooltip behavior adapted from MyGO ui/tooltip.go (MIT, e577a4d7).

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use kurbo::{Affine, Rect, Vec2};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, TextContext, UiEvent,
    corner_shape::corner_shape, style::CornerRadii, text::brush_for_color,
};

use crate::{
    Key, NodeId, Size,
    style::{Color, Theme, resolve_color},
};

mod inline_preview;
mod layer;

pub(crate) use layer::TooltipLayer;
pub(crate) use layer::TooltipPlacement;
use layer::text_rect;

const DELAY: Duration = Duration::from_millis(600);

#[derive(PartialEq)]
pub(crate) struct InlineTip {
    pub(crate) anchor: NodeId,
    pub(crate) index: usize,
    pub(crate) rect: Rect,
    pub(crate) message: Arc<str>,
    pub(crate) preview: Option<(Key, Arc<str>)>,
}

struct Tip {
    id: NodeId,
    message: Arc<str>,
    immediate: bool,
    attached: bool,
    custom: Option<TooltipPlacement>,
    custom_rect: Option<Rect>,
}

#[derive(Default)]
pub(crate) struct Tooltips {
    tips: HashMap<NodeId, Tip>,
    // Visual exit may outlive semantic visibility, never the registered anchor.
    transition: Option<(NodeId, plico::ValueChannel)>,
    pub(crate) animating: bool,
    opacity: f32,
    inline_anchors: HashSet<NodeId>,
    inline: Option<(InlineTip, Tip)>,
    inline_focus: Option<(InlineTip, Tip)>,
    declared_preview: Option<(NodeId, Key)>,
    mounted_preview: Option<(NodeId, Key, NodeId)>,
    hover: Option<NodeId>,
    focus: Option<NodeId>,
    hover_since: Duration,
    focus_since: Duration,
    pointer_focus: bool,
    dismissed: HashSet<NodeId>,
    popup_anchors: HashSet<NodeId>,
    shown: Option<NodeId>,
    bounds: Option<Rect>,
    last_hidden: Option<Duration>,
    deadline: Option<Duration>,
    themed_delay: Option<Duration>,
}

impl Tooltips {
    #[inline]
    pub(crate) fn set(&mut self, anchor: NodeId, message: Option<&str>) {
        self.set_surface(anchor, message, false, None);
    }

    pub(crate) fn set_delay(&mut self, milliseconds: i32) {
        self.themed_delay =
            (milliseconds != 0).then(|| Duration::from_millis(milliseconds.max(0) as u64));
    }

    pub(crate) fn set_surface(
        &mut self,
        anchor: NodeId,
        message: Option<&str>,
        immediate: bool,
        custom: Option<TooltipPlacement>,
    ) {
        if !self.tips.get(&anchor).is_some_and(|tip| tip.attached) {
            self.register(anchor, message, immediate, custom, false);
        }
    }

    pub(crate) fn attach(
        &mut self,
        anchor: NodeId,
        message: &str,
        custom: Option<TooltipPlacement>,
    ) {
        self.register(anchor, Some(message), false, custom, true);
    }

    fn register(
        &mut self,
        anchor: NodeId,
        message: Option<&str>,
        immediate: bool,
        custom: Option<TooltipPlacement>,
        attached: bool,
    ) {
        if let Some(message) = message.filter(|message| !message.is_empty()) {
            let tip = self.tips.entry(anchor).or_insert_with(|| Tip {
                id: NodeId::allocate(anchor.slot()),
                message: Arc::from(message),
                immediate,
                attached,
                custom,
                custom_rect: None,
            });
            if tip.message.as_ref() != message {
                tip.message = Arc::from(message);
            }
            tip.immediate = immediate;
            tip.attached = attached;
            if tip.custom != custom {
                tip.custom_rect = None;
                tip.custom = custom;
            }
        } else if !self.tips.is_empty() {
            self.remove(anchor);
        }
    }

    pub(crate) fn set_inline_anchor(&mut self, anchor: NodeId, present: bool) {
        if present {
            self.inline_anchors.insert(anchor);
        } else if !self.inline_anchors.is_empty() && self.inline_anchors.remove(&anchor) {
            self.remove(anchor);
        }
    }

    pub(crate) fn is_inline_anchor(&self, id: NodeId) -> bool {
        self.inline_anchors.contains(&id)
    }

    pub(crate) fn set_inline_hover(&mut self, next: Option<InlineTip>, now: Duration) -> bool {
        let previous = self.inline.as_ref().map(|(inline, _)| inline);
        if previous == next.as_ref() {
            return false;
        }
        if let (Some(previous), Some(next)) = (previous, &next)
            && previous.anchor == next.anchor
            && previous.index != next.index
        {
            self.dismissed.remove(&next.anchor);
            self.hover_since = now;
        }

        update_inline_tip(&mut self.inline, next);
        true
    }

    pub(crate) fn set_inline_focus(&mut self, next: Option<InlineTip>) -> bool {
        if self.inline_focus.as_ref().map(|(inline, _)| inline) == next.as_ref() {
            return false;
        }
        update_inline_tip(&mut self.inline_focus, next);
        true
    }

    fn inline_entry(&self, anchor: NodeId) -> Option<&(InlineTip, Tip)> {
        self.inline
            .as_ref()
            .into_iter()
            .chain(self.inline_focus.as_ref())
            .find(|(inline, _)| inline.anchor == anchor)
    }

    pub(crate) fn inline_rect(&self, anchor: NodeId) -> Option<Rect> {
        self.inline_entry(anchor).map(|(inline, _)| inline.rect)
    }

    pub(crate) fn has_description(&self, anchor: NodeId) -> bool {
        self.tip(anchor).is_some_and(|tip| !tip.message.is_empty())
    }

    fn tip(&self, anchor: NodeId) -> Option<&Tip> {
        self.tips
            .get(&anchor)
            .or_else(|| self.inline_entry(anchor).map(|(_, tip)| tip))
    }

    pub(crate) fn remove(&mut self, anchor: NodeId) {
        self.inline_anchors.remove(&anchor);
        if self
            .inline
            .as_ref()
            .is_some_and(|(inline, _)| inline.anchor == anchor)
        {
            self.inline = None;
        }
        if self
            .inline_focus
            .as_ref()
            .is_some_and(|(inline, _)| inline.anchor == anchor)
        {
            self.inline_focus = None;
        }
        self.tips.remove(&anchor);
        if self.transition.is_some_and(|(id, _)| id == anchor) {
            self.transition = None;
            self.animating = false;
        }
        if self.hover == Some(anchor) {
            self.hover = None;
            self.deadline = None;
        }
        if self.focus == Some(anchor) {
            self.focus = None;
        }
        self.dismissed.remove(&anchor);
        if self.shown == Some(anchor) {
            self.shown = None;
            self.bounds = None;
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.tips.is_empty() && self.inline_anchors.is_empty()
    }

    pub(crate) fn contains(&self, id: NodeId) -> bool {
        self.tip(id).is_some()
    }

    pub(crate) fn deadline(&self) -> Option<Duration> {
        self.deadline.filter(|_| !self.is_empty())
    }

    pub(crate) fn shown(&self) -> Option<NodeId> {
        self.shown
    }

    pub(crate) fn paint_anchor(
        &mut self,
        now: Duration,
        theme: &Theme,
        reduced: bool,
    ) -> Option<NodeId> {
        self.animating = false;
        self.opacity = 1.;
        let shown = self.shown();
        let id = shown.or_else(|| self.transition.map(|(id, _)| id))?;
        let metrics = theme.metrics;
        if reduced
            || !(metrics.overlay_start_scale > 0. && metrics.overlay_start_scale < 1.)
            || !self.tips.get(&id).is_some_and(|tip| tip.custom.is_none())
        {
            self.transition = None;
            return shown;
        }
        if self.transition.is_none_or(|(old, _)| old != id) {
            self.transition = Some((id, plico::ValueChannel::new(0., now)));
        }
        let (_, channel) = self.transition.as_mut()?;
        let duration = Duration::from_millis(metrics.interaction_ms.into());
        (self.opacity, self.animating) = channel.sample(
            now,
            f32::from(shown.is_some()),
            plico::Animation::tween(duration, plico::Easing::EaseOut),
            false,
        );
        if !self.animating && shown.is_none() {
            self.transition = None;
            return None;
        }
        Some(id)
    }

    pub(crate) fn custom_placement(&self, anchor: NodeId) -> Option<TooltipPlacement> {
        self.tip(anchor)?.custom
    }

    pub(crate) fn set_custom_rect(&mut self, anchor: NodeId, rect: Rect) {
        if let Some(tip) = self.tips.get_mut(&anchor) {
            tip.custom_rect = Some(rect);
        }
    }

    pub(crate) fn shown_custom(&self) -> Option<(NodeId, Option<Key>)> {
        if let Some((anchor, key, _)) = self.inline_preview_request() {
            return Some((anchor, Some(key)));
        }
        let anchor = self.shown?;
        self.custom_placement(anchor).map(|_| (anchor, None))
    }

    pub(crate) fn semantic_focus(&mut self) {
        self.pointer_focus = false;
    }

    pub(crate) fn dismiss(&mut self, id: NodeId) {
        if self.contains(id) {
            self.dismissed.insert(id);
        }
    }

    pub(crate) fn popup_opened(&mut self, anchor: NodeId) {
        self.popup_anchors.insert(anchor);
        self.dismiss(anchor);
    }

    pub(crate) fn popup_closed(&mut self, anchor: NodeId) {
        self.popup_anchors.remove(&anchor);
        self.dismiss(anchor);
    }

    /// Record input modality before focus and ordinary pointer input are routed.
    /// Escape first closes the visible tooltip, even inside a modal.
    pub(crate) fn input(
        &mut self,
        event: &UiEvent,
        pressed: Option<NodeId>,
        now: Duration,
    ) -> bool {
        match event {
            UiEvent::Pointer(event)
                if event.phase == PointerPhase::Down
                    && event.button == Some(PointerButton::Primary) =>
            {
                self.pointer_focus = true;
                if let Some(anchor) = pressed {
                    self.dismiss(anchor);
                }
            }
            UiEvent::Key(key) if key.phase == KeyPhase::Down => match key.key.as_str() {
                "Escape" if self.shown.is_some() => {
                    if let Some(anchor) = self.shown {
                        self.dismiss(anchor);
                    }
                    self.advance(now);
                    return true;
                }
                "Tab" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" => {
                    self.pointer_focus = false;
                }
                "Enter" | " " | "Space" => {
                    if let Some(anchor) = self.focus {
                        self.dismiss(anchor);
                    }
                }
                _ => {}
            },
            _ => {}
        }
        false
    }

    pub(crate) fn refresh(
        &mut self,
        hover: Option<NodeId>,
        focus: Option<NodeId>,
        now: Duration,
    ) -> bool {
        let focus = if self.pointer_focus { None } else { focus };
        let changed = (self.hover, self.focus) != (hover, focus);
        if self.hover != hover {
            self.hover = hover;
            self.hover_since = now;
        }
        if self.focus != focus {
            self.focus = focus;
            self.focus_since = now;
        }
        self.dismissed.retain(|id| {
            Some(*id) == hover || Some(*id) == focus || self.popup_anchors.contains(id)
        });
        self.advance(now) || changed
    }

    pub(crate) fn advance(&mut self, now: Duration) -> bool {
        let hover = self.hover.filter(|id| {
            !self.dismissed.contains(id) && !self.popup_anchors.contains(id) && self.contains(*id)
        });
        let focus = self.focus.filter(|id| {
            !self.dismissed.contains(id) && !self.popup_anchors.contains(id) && self.contains(*id)
        });
        let (shown, deadline) =
            if focus.is_some() && (hover.is_none() || self.focus_since >= self.hover_since) {
                (focus, None)
            } else if let Some(hover) = hover {
                let delay = self.themed_delay.unwrap_or(DELAY);
                let warm = self.shown.is_some()
                    || self.last_hidden.is_some_and(|hidden| {
                        self.hover_since <= hidden.saturating_add(delay * 2 / 3)
                    });
                let delay = if self.tip(hover).is_some_and(|t| t.immediate) {
                    Duration::ZERO
                } else {
                    delay
                };
                let ready = self.hover_since.saturating_add(delay);
                if warm || now >= ready {
                    (Some(hover), None)
                } else {
                    (None, Some(ready))
                }
            } else {
                (None, None)
            };
        let changed = (shown, deadline) != (self.shown, self.deadline);
        if shown != self.shown {
            if self.shown.is_some() {
                self.last_hidden = Some(now);
            }
            self.bounds = None;
            self.shown = shown;
        }
        self.deadline = deadline;
        changed || self.animating
    }

    pub(crate) fn describe(&self, anchor: NodeId, node: &mut SemanticNode) -> Option<SemanticNode> {
        let tip = self.tip(anchor)?;
        if tip.message.is_empty() {
            return None;
        }
        node.described_by.push(tip.id.raw());
        let rect = if self.shown == Some(anchor) {
            tip.custom_rect.or(self.bounds).unwrap_or_default()
        } else {
            Rect::ZERO
        };
        Some(SemanticNode::new(
            tip.id.raw(),
            SemanticRole::Tooltip,
            Some(tip.message.to_string()),
            [
                rect.x0 as f32,
                rect.y0 as f32,
                rect.x1 as f32,
                rect.y1 as f32,
            ],
        ))
    }

    pub(crate) fn paint(
        &mut self,
        anchor: Rect,
        viewport: Size,
        scene: &mut Scene,
        text: &mut TextContext,
        theme: &Theme,
        transform: Affine,
    ) {
        let Some(tip) = self
            .shown
            .or_else(|| self.transition.map(|(id, _)| id))
            .and_then(|id| self.tip(id))
        else {
            return;
        };
        if let Some((anchor, key, _)) = self.inline_preview_request()
            && (self.declared_preview != Some((anchor, key))
                || self
                    .mounted_preview
                    .is_some_and(|(id, active, _)| (id, active) == (anchor, key)))
        {
            self.bounds = None;
            return;
        }
        if tip.message.is_empty() {
            self.bounds = None;
            return;
        }
        if tip.custom.is_some() {
            return;
        }
        let unit = f64::from(theme.metrics.spacing);
        let (pad_x, pad_y) = (2. * unit, unit);
        let max_w = f64::from(viewport.width);
        let max_h = f64::from(viewport.height);
        let width = (unit * 80.).min(max_w - 2. * (unit + pad_x));
        if width <= 0. || max_h <= 2. * unit {
            self.bounds = None;
            return;
        }
        let layout = text.layout_label(
            tip.message.clone(),
            f32::from(theme.metrics.label_size),
            400.,
            brush_for_color(resolve_color(theme, Color::Surface)),
            Some(width as f32),
            false,
        );
        let w = f64::from(layout.width().ceil()).min(width) + 2. * pad_x;
        let h = (f64::from(layout.height().ceil()) + 2. * pad_y).min(max_h - 2. * unit);
        let rect = text_rect(kurbo::Size::new(w, h), anchor, viewport, unit);
        let (x, y) = (rect.x0, rect.y0);
        self.bounds = self.shown.map(|_| rect);
        if self.opacity <= 0. {
            return;
        }
        let transform = if self.opacity < 1. {
            scene.push_opacity_layer(self.opacity);
            let remaining = f64::from(1. - self.opacity);
            let scale = 1. - f64::from(1. - theme.metrics.overlay_start_scale) * remaining;
            let distance = f64::from(theme.metrics.popup_slide);
            let dy = if rect.center().y < anchor.center().y {
                distance
            } else {
                -distance
            };
            transform
                * Affine::translate((0., dy * remaining))
                * Affine::scale_about(scale, rect.center())
        } else {
            transform
        };
        let radius = 1.25 * unit;
        let shape = corner_shape(rect, CornerRadii::uniform(radius as f32), 1.);
        scene.draw_box_shadow(
            transform,
            rect + Vec2::new(0., 2.),
            peniko::Color::from_rgba8(0, 0, 0, 51),
            radius,
            4.,
        );
        scene.fill_transformed(transform, resolve_color(theme, Color::Foreground), &shape);
        scene.push_clip_layer(transform, &shape);
        layout.draw(
            text,
            scene,
            transform * Affine::translate((x + pad_x, y + pad_y)),
        );
        scene.pop_layer();
        if self.opacity < 1. {
            scene.pop_layer();
        }
    }
}

fn update_inline_tip(slot: &mut Option<(InlineTip, Tip)>, next: Option<InlineTip>) {
    let previous = slot.take();
    *slot = next.map(|next| {
        let reused =
            previous.filter(|(old, _)| old.anchor == next.anchor && old.index == next.index);
        let id = reused.map_or_else(|| NodeId::allocate(next.anchor.slot()), |(_, tip)| tip.id);
        let tip = Tip {
            id,
            message: Arc::clone(&next.message),
            immediate: false,
            attached: false,
            custom: None,
            custom_rect: None,
        };
        (next, tip)
    });
}
