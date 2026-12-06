//! Single-pass aspect-ratio container widget (eliminates manual window-pixel
//! subtraction such as Framebank's `height - 239. - footer`).

use plico_renderer::Scene;

use crate::{
    ui::Ui,
    widget::{BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Point, Size, Widget, WidgetSpec},
};

pub struct AspectFitWidget {
    pub aspect_ratio: f32,
    pub grow: f32,
    pub fitted_size: Size,
}

impl Widget for AspectFitWidget {
    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            flex_grow: self.grow,
            flex_basis: if self.grow > 0. {
                taffy::Dimension::length(0.)
            } else {
                taffy::Dimension::auto()
            },
            align_self: Some(taffy::AlignSelf::STRETCH),
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let avail_w = if constraints.max.width.is_finite() {
            constraints.max.width.max(0.)
        } else {
            0.
        };
        let avail_h = if constraints.max.height.is_finite() {
            constraints.max.height.max(0.)
        } else {
            0.
        };
        let ratio = self.aspect_ratio.max(1e-4);
        let (fit_w, fit_h) = if avail_w / avail_h.max(1e-4) > ratio {
            (avail_h * ratio, avail_h)
        } else {
            (avail_w, avail_w / ratio)
        };
        self.fitted_size = Size::new(fit_w, fit_h);
        let ox = ((avail_w - fit_w) * 0.5).max(0.);
        let oy = ((avail_h - fit_h) * 0.5).max(0.);
        for child in cx.children() {
            cx.layout_child(child, BoxConstraints::tight(self.fitted_size));
            cx.place_child(child, Point::new(ox, oy));
        }
        constraints.constrain(Size::new(avail_w, avail_h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    crate::impl_widget_any!();
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct AspectFit {
    aspect_ratio: f32,
    grow: f32,
}

impl AspectFit {
    pub fn grow(mut self, value: f32) -> Self {
        self.grow = value;
        self
    }

    #[track_caller]
    pub fn show<R>(self, ui: &mut Ui<'_>, child: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        ui.container(self, child).2
    }
}

impl WidgetSpec for AspectFit {
    type Widget = AspectFitWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            AspectFitWidget {
                aspect_ratio: self.aspect_ratio,
                grow: self.grow,
                fitted_size: Size::ZERO,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.aspect_ratio != self.aspect_ratio || widget.grow != self.grow {
            widget.aspect_ratio = self.aspect_ratio;
            widget.grow = self.grow;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

/// Declare a single-pass aspect-fit stage container (`width / height`).
#[inline]
pub fn aspect_fit(aspect_ratio: f32) -> AspectFit {
    AspectFit {
        aspect_ratio,
        grow: 1.,
    }
}
