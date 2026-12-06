//! Retained vector canvas with paint-only animation.

use std::time::Duration;

use kurbo::Affine;
use plico::drawing::Drawing;
use plico_renderer::{SemanticNode, SemanticRole, corner_shape::corner_shape, style::CornerRadii};

use crate::{
    BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Scene, Size, Ui, Widget, WidgetSpec,
    impl_box_style_methods,
    style::{BoxStyle, FlexDirection},
};

/// The bounds and clock sampled for the current canvas paint.
#[derive(Clone, Copy, Debug)]
pub struct CanvasFrame {
    pub size: Size,
    pub device_scale: f64,
    pub now: Duration,
    pub reduce_motion: bool,
}

type Paint<T> = fn(&T, CanvasFrame, &mut Drawing) -> bool;

/// A vector surface whose paint function receives immutable application state.
/// Returning `true` requests another paint without rebuilding the view.
#[must_use = "call .show(ui) to render"]
pub struct Canvas<T> {
    state: T,
    style: BoxStyle,
    paint: Paint<T>,
    semantics: Option<(SemanticRole, String)>,
}

impl<T: PartialEq + 'static> Canvas<T> {
    impl_box_style_methods!(style);

    pub(super) fn named_semantics(mut self, role: SemanticRole, label: &str) -> Self {
        self.semantics = Some((role, label.into()));
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) {
        ui.widget(self);
    }
}

impl<T: 'static> Widget for Canvas<T> {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.style
            .resolve_size(constraints, constraints.min.width, constraints.min.height)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        let frame = CanvasFrame {
            now: cx.now(),
            reduce_motion: cx.display_preferences().reduce_motion,
            size: cx.size(),
            device_scale: cx.device_scale(),
        };
        let mut drawing = std::mem::take(&mut cx.tree.canvas_drawing);
        if (self.paint)(&self.state, frame, &mut drawing) && !frame.reduce_motion {
            cx.repaint_next_frame();
        }
        if self.style.clip {
            let shape = corner_shape(
                cx.rect(),
                CornerRadii::uniform(self.style.radius),
                self.style.corner_smoothing,
            );
            scene.push_clip_layer(Affine::IDENTITY, &shape);
        }
        plico_renderer::drawing::paint(scene, &drawing, cx.theme());
        if self.style.clip {
            scene.pop_layer();
        }
        drawing.clear();
        cx.tree.canvas_drawing = drawing;
    }

    fn accessibility(&self, _: &crate::AccessCx<'_>, node: &mut SemanticNode) {
        if let Some((role, label)) = &self.semantics {
            node.role = *role;
            node.label = Some(label.clone());
        }
    }

    crate::impl_widget_any!();
}

impl<T: PartialEq + 'static> WidgetSpec for Canvas<T> {
    type Widget = Self;
    type Response = ();

    fn mount(self) -> (Self, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let mut dirty = if self.style != widget.style {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        } else if self.state != widget.state || !std::ptr::fn_addr_eq(self.paint, widget.paint) {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::empty()
        };
        if self.semantics != widget.semantics {
            dirty |= DirtyFlags::ACCESS;
        }
        *widget = self;
        (dirty, ())
    }
}

/// Declare a vector canvas. Set its size with the usual owned style methods.
pub fn canvas<T>(state: T, paint: Paint<T>) -> Canvas<T> {
    Canvas {
        state,
        style: BoxStyle::default(),
        paint,
        semantics: None,
    }
}
