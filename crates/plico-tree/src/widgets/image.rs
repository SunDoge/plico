//! Owned `bitmap(...)` raster image widget rendering `plico::Bitmap` RGBA pixels.

use std::any::Any;
use std::hash::Hash;

use kurbo::Affine;
use peniko::{ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use plico::Bitmap;
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::BoxStyle,
    ui::Ui,
    widget::{BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Size, Widget, WidgetSpec},
};

pub struct BitmapWidget {
    bitmap: Bitmap,
    image_data: ImageData,
    style: BoxStyle,
    cover: bool,
}

impl BitmapWidget {
    fn make_image_data(bitmap: &Bitmap) -> ImageData {
        let [width, height] = bitmap.dimensions();
        ImageData {
            data: bitmap.pixel_blob(),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width,
            height,
        }
    }
}

impl Widget for BitmapWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style
            .to_taffy_flex(crate::style::FlexDirection::Column)
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let [bw, bh] = self.bitmap.dimensions();
        let w = match self.style.width {
            crate::Length::Px(v) => v,
            crate::Length::Percent(p) if constraints.max.width.is_finite() => {
                constraints.max.width * (p / 100.)
            }
            _ => bw as f32,
        };
        let h = match self.style.height {
            crate::Length::Px(v) => v,
            crate::Length::Percent(p) if constraints.max.height.is_finite() => {
                constraints.max.height * (p / 100.)
            }
            _ => bh as f32,
        };
        constraints.constrain(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let iw = f64::from(self.image_data.width);
        let ih = f64::from(self.image_data.height);
        if iw <= 0. || ih <= 0. {
            return;
        }
        let rect = cx.rect();
        let rw = rect.width();
        let rh = rect.height();
        let scale = if self.cover {
            (rw / iw).max(rh / ih)
        } else {
            (rw / iw).min(rh / ih)
        };
        let dw = iw * scale;
        let dh = ih * scale;
        let dx = rect.x0 + (rw - dw) * 0.5;
        let dy = rect.y0 + (rh - dh) * 0.5;

        let clip = corner_shape(
            rect,
            CornerRadii::uniform(self.style.radius),
            self.style.corner_smoothing,
        );
        scene.push_clip_layer(Affine::IDENTITY, &clip);
        let transform = Affine::translate((dx, dy)) * Affine::scale(scale);
        scene.draw_image(
            ImageBrush {
                image: &self.image_data,
                sampler: Default::default(),
            },
            transform,
        );
        scene.pop_layer();
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Owned raster bitmap builder.
#[must_use = "call .show(ui) to render"]
pub struct BitmapView<'a> {
    key: Option<Key>,
    bitmap: &'a Bitmap,
    style: BoxStyle,
    cover: bool,
}

impl<'a> BitmapView<'a> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn cover(mut self, cover: bool) -> Self {
        self.cover = cover;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) {
        let _ = ui.widget(self);
    }
}

impl WidgetSpec for BitmapView<'_> {
    type Widget = BitmapWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let image_data = BitmapWidget::make_image_data(self.bitmap);
        (
            BitmapWidget {
                bitmap: self.bitmap.clone(),
                image_data,
                style: self.style,
                cover: self.cover,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.bitmap != *self.bitmap {
            widget.bitmap = self.bitmap.clone();
            widget.image_data = BitmapWidget::make_image_data(self.bitmap);
            dirty |= DirtyFlags::PAINT;
        }
        if widget.style != self.style || widget.cover != self.cover {
            widget.style = self.style;
            widget.cover = self.cover;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

/// Declare a decoded RGBA raster bitmap.
#[inline]
pub fn bitmap(frame: &Bitmap) -> BitmapView<'_> {
    BitmapView {
        key: None,
        bitmap: frame,
        style: BoxStyle::default(),
        cover: false,
    }
}
