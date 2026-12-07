//! Window-level tooltip behavior adapted from MyGO ui/tooltip.go (MIT, e577a4d7).

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use kurbo::{Affine, Rect, Vec2};
use peniko::Fill;
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, TextContext, UiEvent,
    corner_shape::corner_shape,
    style::{CornerRadii, TextAlign},
    text::{brush_for_color, layout_text_styled},
};

use crate::{
    BoxConstraints, DirtyFlags, LayoutCx, NodeId, PaintCx, Point, Size, Widget, WidgetSpec,
    style::{Color, Theme, resolve_color},
};

const DELAY: Duration = Duration::from_millis(600);
const WARM: Duration = Duration::from_millis(400);

#[derive(PartialEq)]
pub(crate) struct InlineTip {
    pub(crate) anchor: NodeId,
    pub(crate) index: usize,
    pub(crate) rect: Rect,
    pub(crate) message: Arc<str>,
}

struct Tip {
    id: NodeId,
    message: Arc<str>,
    immediate: bool,
    custom_bounds: Option<Rect>,
}

#[derive(Default)]
pub(crate) struct Tooltips {
    tips: HashMap<NodeId, Tip>,
    inline_anchors: HashSet<NodeId>,
    inline: Option<(InlineTip, Tip)>,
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
}

impl Tooltips {
    #[inline]
    pub(crate) fn set(&mut self, anchor: NodeId, message: Option<&str>) {
        self.set_surface(anchor, message, false, None);
    }

    pub(crate) fn set_surface(
        &mut self,
        anchor: NodeId,
        message: Option<&str>,
        immediate: bool,
        custom_bounds: Option<Rect>,
    ) {
        if let Some(message) = message.filter(|message| !message.is_empty()) {
            let tip = self.tips.entry(anchor).or_insert_with(|| Tip {
                id: NodeId::allocate(anchor.slot()),
                message: Arc::from(message),
                immediate,
                custom_bounds,
            });
            if tip.message.as_ref() != message {
                tip.message = Arc::from(message);
            }
            tip.immediate = immediate;
            tip.custom_bounds = custom_bounds;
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

        let previous = self.inline.take();
        self.inline = next.map(|next| {
            let id = previous
                .filter(|(previous, _)| {
                    previous.anchor == next.anchor && previous.index == next.index
                })
                .map_or_else(|| NodeId::allocate(next.anchor.slot()), |(_, tip)| tip.id);
            let tip = Tip {
                id,
                message: Arc::clone(&next.message),
                immediate: false,
                custom_bounds: None,
            };
            (next, tip)
        });
        true
    }

    pub(crate) fn inline_rect(&self, anchor: NodeId) -> Option<Rect> {
        self.inline
            .as_ref()
            .filter(|(inline, _)| inline.anchor == anchor)
            .map(|(inline, _)| inline.rect)
    }

    fn tip(&self, anchor: NodeId) -> Option<&Tip> {
        self.tips.get(&anchor).or_else(|| {
            let (inline, tip) = self.inline.as_ref()?;
            (inline.anchor == anchor).then_some(tip)
        })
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
        self.tips.remove(&anchor);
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

    pub(crate) fn custom_bounds(&self, anchor: NodeId) -> Option<Rect> {
        self.tip(anchor)?.custom_bounds
    }

    pub(crate) fn shown_custom(&self) -> Option<NodeId> {
        self.shown
            .filter(|&id| self.tip(id).is_some_and(|tip| tip.custom_bounds.is_some()))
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
                let warm = self.shown.is_some()
                    || self
                        .last_hidden
                        .is_some_and(|hidden| self.hover_since <= hidden.saturating_add(WARM));
                let delay = if self.tip(hover).is_some_and(|t| t.immediate) {
                    Duration::ZERO
                } else {
                    DELAY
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
        changed
    }

    pub(crate) fn describe(&self, anchor: NodeId, node: &mut SemanticNode) -> Option<SemanticNode> {
        let tip = self.tip(anchor)?;
        node.described_by.push(tip.id.raw());
        let rect = if self.shown == Some(anchor) {
            self.bounds.unwrap_or_default()
        } else {
            Rect::ZERO
        };
        Some(SemanticNode {
            id: tip.id.raw(),
            role: SemanticRole::Tooltip,
            label: Some(tip.message.to_string()),
            value: None,
            numeric_value: None,
            min_numeric_value: None,
            max_numeric_value: None,
            numeric_value_step: None,
            bounds: [
                rect.x0 as f32,
                rect.y0 as f32,
                rect.x1 as f32,
                rect.y1 as f32,
            ],
            children: Vec::new(),
            controls: Vec::new(),
            described_by: Vec::new(),
            relations: None,
            active_descendant: None,
            disabled: false,
            states: Default::default(),
        })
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
        let Some(tip) = self.shown.and_then(|id| self.tip(id)) else {
            return;
        };
        if let Some(bounds) = tip.custom_bounds {
            self.bounds = Some(custom_rect(bounds, anchor, viewport));
            return;
        }
        let unit = f64::from(theme.metrics.spacing);
        let (pad_x, pad_y, gap) = (2. * unit, 1.25 * unit, 1.5 * unit);
        let max_w = f64::from(viewport.width);
        let max_h = f64::from(viewport.height);
        let width = (unit * 80.).min(max_w - 2. * (unit + pad_x));
        if width <= 0. || max_h <= 2. * unit {
            self.bounds = None;
            return;
        }
        let layout = layout_text_styled(
            text,
            tip.message.clone(),
            f32::from(theme.metrics.font_size.saturating_sub(1)),
            400.,
            false,
            None,
            TextAlign::Start,
            brush_for_color(resolve_color(theme, Color::Surface)),
            Arc::from([]),
            None,
            Some(width as f32),
        );
        let w = f64::from(layout.width().ceil()).min(width) + 2. * pad_x;
        let h = (f64::from(layout.height().ceil()) + 2. * pad_y).min(max_h - 2. * unit);
        let x = (anchor.center().x - w / 2.).clamp(unit, (max_w - unit - w).max(unit));
        let above = anchor.y0 - gap - h;
        let y = if above >= unit {
            above
        } else {
            anchor.y1 + gap
        }
        .clamp(unit, max_h - h - unit);
        let rect = Rect::new(x, y, x + w, y + h);
        self.bounds = Some(rect);
        let radius = 1.25 * unit;
        let shape = corner_shape(rect, CornerRadii::uniform(radius as f32), 1.);
        scene.draw_box_shadow(
            transform,
            rect + Vec2::new(0., 2.),
            peniko::Color::from_rgba8(0, 0, 0, 51),
            radius,
            4.,
        );
        scene.fill(
            Fill::NonZero,
            transform,
            resolve_color(theme, Color::Foreground),
            None,
            &shape,
        );
        scene.push_clip_layer(transform, &shape);
        let glyphs = text.glyph_scene(&layout);
        scene.append_cached_scene(
            (*glyphs).clone(),
            transform * Affine::translate((x + pad_x, y + pad_y)),
        );
        scene.pop_layer();
    }
}

fn custom_rect(bounds: Rect, anchor: Rect, viewport: Size) -> Rect {
    let x = (anchor.x0 + bounds.x0).clamp(0., (f64::from(viewport.width) - bounds.width()).max(0.));
    let y =
        (anchor.y0 + bounds.y0).clamp(0., (f64::from(viewport.height) - bounds.height()).max(0.));
    Rect::from_origin_size((x, y), bounds.size())
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct TooltipLayer {
    pub(crate) anchor: NodeId,
    pub(crate) bounds: Rect,
}

impl Widget for TooltipLayer {
    fn is_overlay(&self) -> bool {
        true
    }

    fn is_inert(&self) -> bool {
        true
    }

    fn overlay_anchor(&self) -> Option<NodeId> {
        Some(self.anchor)
    }

    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::None,
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let Some(anchor) = cx.tree.rect_of(self.anchor) else {
            return Size::ZERO;
        };
        let rect = custom_rect(self.bounds, anchor, constraints.max);
        let size = Size::new(rect.width() as f32, rect.height() as f32);
        for child in cx.children() {
            cx.layout_child(child, BoxConstraints::tight(size));
            cx.place_child(child, Point::ZERO);
        }
        cx.tree
            .set_child_origin(cx.node_id, Point::new(rect.x0 as f32, rect.y0 as f32));
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if cx.size() != Size::ZERO {
            cx.paint_children(scene);
        }
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for TooltipLayer {
    type Widget = Self;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (self, ())
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let dirty = if self == *widget {
            DirtyFlags::empty()
        } else {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        };
        *widget = self;
        (dirty, ())
    }
}
