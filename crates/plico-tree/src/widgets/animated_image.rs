//! Animated image presentation on the retained frame clock.

use std::cell::RefCell;

use crate::widget::prelude::*;
use plico_renderer::image_surface::{ImageSurface, ImageSurfaceState};

#[must_use = "call .show(ui) to render the image"]
pub struct AnimatedImageView<'a> {
    state: &'a ImageSurfaceState,
    style: BoxStyle,
}

pub struct AnimatedImageWidget {
    state: ImageSurfaceState,
    surface: RefCell<ImageSurface>,
    style: BoxStyle,
    revision: u64,
}

impl Widget for AnimatedImageWidget {
    crate::widget::impl_taffy_box_style!(Column);

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.style.resolve_size(constraints, 0., 0.)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let now = cx.now();
        let rect = cx.rect();
        cx.paint_box(scene, &self.style);
        if let Some(delay) = self.surface.borrow_mut().paint_at(
            scene,
            rect,
            now,
            cx.display_preferences().reduce_motion,
        ) {
            if delay.is_zero() {
                cx.repaint_next_frame();
            } else {
                cx.repaint_at(now.saturating_add(delay));
            }
        }
    }
}

leaf_component!(styled AnimatedImageView<'_>);

impl WidgetSpec for AnimatedImageView<'_> {
    type Widget = AnimatedImageWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            AnimatedImageWidget {
                state: self.state.clone(),
                surface: RefCell::new(ImageSurface::new(self.state.clone())),
                style: self.style,
                revision: self.state.revision(),
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, ()) {
        let mut dirty = widget.style.update(self.style);
        let revision = self.state.revision();
        if !widget.state.same_source(self.state) {
            widget.state = self.state.clone();
            *widget.surface.get_mut() = ImageSurface::new(widget.state.clone());
            dirty |= DirtyFlags::PAINT;
        }
        dirty.update(&mut widget.revision, revision, DirtyFlags::PAINT);
        (dirty, ())
    }
}

/// Present decoded frames. The host owns loading and must redeclare when the resource changes.
pub fn animated_image(state: &ImageSurfaceState) -> AnimatedImageView<'_> {
    AnimatedImageView {
        state,
        style: BoxStyle::default(),
    }
}
