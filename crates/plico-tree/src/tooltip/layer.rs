//! Inert tooltip portals, including measured caller content.

use kurbo::{Affine, Rect};
use plico_renderer::Scene;

use crate::{
    BoxConstraints, DirtyFlags, Key, LayoutCx, NodeId, PaintCx, Point, Size, Widget, WidgetSpec,
};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum TooltipPlacement {
    Fixed(Rect),
    AboveOrBelow,
}

pub(super) fn text_rect(size: kurbo::Size, anchor: Rect, viewport: Size, margin: f64) -> Rect {
    let max_w = f64::from(viewport.width);
    let max_h = f64::from(viewport.height);
    let gap = 1.5 * margin;
    let x = (anchor.center().x - size.width / 2.)
        .clamp(margin, (max_w - margin - size.width).max(margin));
    let above = anchor.y0 - gap - size.height;
    let y = if above >= margin {
        above
    } else {
        anchor.y1 + gap
    }
    .clamp(margin, (max_h - size.height - margin).max(margin));
    Rect::from_origin_size((x, y), size)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct TooltipLayer {
    pub(crate) anchor: NodeId,
    pub(crate) placement: TooltipPlacement,
}

pub(crate) struct LayerWidget {
    layout: TooltipLayer,
    origin: Point,
}

impl Widget for LayerWidget {
    fn is_overlay(&self) -> bool {
        true
    }
    fn is_inert(&self) -> bool {
        true
    }
    fn overlay_anchor(&self) -> Option<NodeId> {
        Some(self.layout.anchor)
    }
    fn overlay_origin(&self) -> Point {
        self.origin
    }

    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::None,
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let Some(anchor) = cx.tree.rect_of(self.layout.anchor) else {
            return Size::ZERO;
        };
        let viewport = constraints.max;
        let children = cx.children();
        let rect = match self.layout.placement {
            TooltipPlacement::Fixed(bounds) => {
                let x = (anchor.x0 + bounds.x0)
                    .clamp(0., (f64::from(viewport.width) - bounds.width()).max(0.));
                let y = (anchor.y0 + bounds.y0)
                    .clamp(0., (f64::from(viewport.height) - bounds.height()).max(0.));
                let size = Size::new(bounds.width() as f32, bounds.height() as f32);
                for &child in &children {
                    cx.layout_child(child, BoxConstraints::tight(size));
                }
                Rect::from_origin_size((x, y), bounds.size())
            }
            TooltipPlacement::AboveOrBelow => {
                let [child] = children.as_slice() else {
                    return Size::ZERO;
                };
                let margin = f32::from(cx.theme().metrics.spacing)
                    .min(viewport.width.min(viewport.height) * 0.5);
                let limit = Size::new(viewport.width - 2. * margin, viewport.height - 2. * margin);
                let size = cx.layout_child(*child, BoxConstraints::loose(limit));
                text_rect(
                    kurbo::Size::new(f64::from(size.width), f64::from(size.height)),
                    anchor,
                    viewport,
                    f64::from(margin),
                )
            }
        };
        for child in children {
            cx.place_child(child, Point::ZERO);
        }
        self.origin = Point::new(rect.x0 as f32, rect.y0 as f32);
        cx.tree.set_child_origin(cx.node_id, self.origin);
        cx.tree.tooltips.set_custom_rect(self.layout.anchor, rect);
        Size::new(rect.width() as f32, rect.height() as f32)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if cx.size() != Size::ZERO {
            if self.layout.placement == TooltipPlacement::AboveOrBelow {
                scene.push_clip_layer(Affine::IDENTITY, &cx.rect());
            }
            cx.paint_children(scene);
            if self.layout.placement == TooltipPlacement::AboveOrBelow {
                scene.pop_layer();
            }
        }
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for TooltipLayer {
    type Widget = LayerWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        Some(Key::of(("tooltip", self.anchor)))
    }

    fn mount(self) -> (LayerWidget, ()) {
        (
            LayerWidget {
                layout: self,
                origin: Point::ZERO,
            },
            (),
        )
    }

    fn update(self, widget: &mut LayerWidget) -> (DirtyFlags, ()) {
        let dirty = if self == widget.layout {
            DirtyFlags::empty()
        } else {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        };
        widget.layout = self;
        (dirty, ())
    }
}
