use kurbo::Affine;
use plico_renderer::{ExternalSurface, SemanticNode, SemanticRole};

use crate::{
    BoxConstraints, BoxStyle, DirtyFlags, LayoutCx, PaintCx, Scene, Size, Ui, Widget, WidgetSpec,
};

/// A GPU image supplied by the native renderer. Preserves the image's aspect ratio.
#[must_use = "call .show(ui) to declare the surface"]
pub struct ExternalSurfaceView {
    surface: ExternalSurface,
    label: String,
    style: BoxStyle,
}

pub fn external_surface(surface: ExternalSurface, label: impl Into<String>) -> ExternalSurfaceView {
    ExternalSurfaceView {
        surface,
        label: label.into(),
        style: BoxStyle::default(),
    }
}

impl ExternalSurfaceView {
    crate::impl_box_style_methods!(style);

    pub fn show(self, ui: &mut Ui<'_>) {
        ui.widget(self);
    }
}

impl Widget for ExternalSurfaceView {
    crate::widget::impl_taffy_box_style!(Column);

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let [width, height] = self.surface.dimensions();
        self.style
            .resolve_size(constraints, width as f32, height as f32)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        let [width, height] = self.surface.dimensions().map(f64::from);
        let rect = cx.rect();
        let scale = (rect.width() / width).min(rect.height() / height);
        if width > 0. && height > 0. && scale.is_finite() && scale > 0. {
            let x = rect.x0 + (rect.width() - width * scale) / 2.;
            let y = rect.y0 + (rect.height() - height * scale) / 2.;
            scene.draw_external_surface(
                self.surface.clone(),
                Affine::translate((x, y)) * Affine::scale(scale),
                1.,
            );
        }
    }

    fn accessibility(&self, _: &crate::AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Image;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for ExternalSurfaceView {
    type Widget = Self;
    type Response = ();

    fn mount(self) -> (Self, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if self.style != widget.style || self.surface.dimensions() != widget.surface.dimensions() {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if self.surface != widget.surface {
            dirty |= DirtyFlags::PAINT;
        }
        if self.label != widget.label {
            dirty |= DirtyFlags::ACCESS;
        }
        *widget = self;
        (dirty, ())
    }
}
