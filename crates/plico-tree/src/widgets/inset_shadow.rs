//! A stackable, non-interactive inset shadow layer.

use kurbo::{Affine, Vec2};
use plico::BoxShadow;
use plico_renderer::{Scene, ShadowProfile, corner_shape::corner_shape, style::CornerRadii};

use crate::{
    BoxConstraints, BoxStyle, DirtyFlags, FlexDirection, LayoutCx, PaintCx, Size, Ui, Widget,
    WidgetSpec, impl_box_style_methods, style::resolve_color,
};

#[must_use = "call .show(ui) to render the shadow"]
#[derive(PartialEq)]
pub struct InsetShadow {
    shadow: BoxShadow,
    style: BoxStyle,
}

impl InsetShadow {
    impl_box_style_methods!(style);

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) {
        ui.widget(self);
    }
}

impl Widget for InsetShadow {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.style.resolve_size(constraints, 0., 0.)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let shadow = self.shadow;
        if !shadow.valid() || shadow.opacity <= 0. {
            return;
        }
        let rect = cx.rect();
        let radius = self.style.radius;
        let smoothing = self.style.corner_smoothing;
        let scale = cx.device_scale();
        let snap = |offset: f32| (f64::from(offset) * scale).round() / scale;
        let hole = rect.inset(-f64::from(shadow.spread))
            + Vec2::new(snap(shadow.offset_x), snap(shadow.offset_y));
        let clip = corner_shape(rect, CornerRadii::uniform(radius), smoothing);
        scene.push_clip_layer(Affine::IDENTITY, &clip);
        scene.draw_inset_box_shadow_profile(
            Affine::IDENTITY,
            rect,
            hole,
            resolve_color(cx.theme(), shadow.color).multiply_alpha(shadow.opacity),
            ShadowProfile {
                radius: f64::from((radius - shadow.spread).max(0.)),
                std_dev: f64::from(shadow.blur.max(0.)) / 2.,
                corner_smoothing: smoothing,
            },
        );
        scene.pop_layer();
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for InsetShadow {
    type Widget = Self;
    type Response = ();

    fn mount(self) -> (Self::Widget, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if self.style != widget.style {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if self.shadow != widget.shadow {
            dirty |= DirtyFlags::PAINT;
        }
        *widget = self;
        (dirty, ())
    }
}

/// Place this layer after the background and before the content.
pub fn inset_shadow(shadow: BoxShadow) -> InsetShadow {
    InsetShadow {
        shadow,
        style: BoxStyle::default(),
    }
}
