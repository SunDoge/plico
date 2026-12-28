//! A stackable, non-interactive inset shadow layer.

use crate::widget::prelude::*;
use kurbo::Vec2;
use plico::BoxShadow;
use plico_renderer::BoxContour;
use plico_renderer::ShadowProfile;

#[must_use = "call .show(ui) to render the shadow"]
#[derive(PartialEq)]
pub struct InsetShadow {
    shadow: BoxShadow,
    style: BoxStyle,
}

leaf_component!(styled InsetShadow);

impl Widget for InsetShadow {
    crate::widget::impl_taffy_box_style!(Column);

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
        scene.push_box_clip(
            Affine::IDENTITY,
            BoxContour::new(rect, radius).smoothing(smoothing),
        );
        scene.draw_inset_box_shadow(
            Affine::IDENTITY,
            rect,
            hole,
            cx.color(shadow.color).multiply_alpha(shadow.opacity),
            ShadowProfile::new(
                f64::from((radius - shadow.spread).max(0.)),
                f64::from(shadow.blur.max(0.)) / 2.,
            )
            .smoothing(smoothing),
        );
        scene.pop_layer();
    }
}

impl WidgetSpec for InsetShadow {
    retain_fields!(Self {
        STYLE => style;
        PAINT => shadow;
    });
}

/// Place this layer after the background and before the content.
pub fn inset_shadow(shadow: BoxShadow) -> InsetShadow {
    InsetShadow {
        shadow,
        style: BoxStyle::default(),
    }
}
