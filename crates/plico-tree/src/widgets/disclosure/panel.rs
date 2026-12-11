//! Measure content at its natural height and clip it to the animated extent.

use kurbo::Affine;

use crate::{
    BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Point, Scene, Size, Widget, WidgetSpec,
};

pub(super) struct Panel {
    pub(super) progress: f32,
    pub(super) opacity: f32,
    pub(super) open: bool,
}

impl Widget for Panel {
    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            flex_shrink: 0.,
            size: taffy::Size {
                width: taffy::Dimension::percent(1.),
                height: taffy::Dimension::auto(),
            },
            ..taffy::Style::DEFAULT
        }
    }

    fn is_inert(&self) -> bool {
        !self.open
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let Some(&child) = cx.children().first() else {
            return constraints.min;
        };
        let size = cx.layout_child(
            child,
            BoxConstraints {
                min: Size::new(constraints.min.width, 0.),
                max: Size::new(constraints.max.width, f32::INFINITY),
            },
        );
        cx.place_child(child, Point::ZERO);
        constraints.constrain(Size::new(size.width, size.height * self.progress))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if self.progress <= 0. || self.opacity <= 0. {
            return;
        }
        if self.opacity < 1. {
            scene.push_layer(
                peniko::BlendMode::default(),
                self.opacity,
                Affine::IDENTITY,
                &cx.rect(),
                None,
            );
        } else if self.progress < 1. {
            scene.push_clip_layer(Affine::IDENTITY, &cx.rect());
        }
        cx.paint_children(scene);
        if self.progress < 1. || self.opacity < 1. {
            scene.pop_layer();
        }
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for Panel {
    type Widget = Self;
    type Response = ();

    fn mount(self) -> (Self, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if self.progress != widget.progress {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if self.opacity != widget.opacity {
            dirty |= DirtyFlags::PAINT;
        }
        if self.open != widget.open {
            dirty |= DirtyFlags::ACCESS;
        }
        *widget = self;
        (dirty, ())
    }
}
