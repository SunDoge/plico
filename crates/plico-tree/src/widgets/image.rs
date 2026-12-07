//! Owned `bitmap(...)` and `image(...)` raster widgets rendering `plico::Bitmap`
//! and `plico::ImageAsset` with shared zero-copy `peniko::ImageData` painting.

use std::{hash::Hash, time::Duration};

use kurbo::{Affine, Rect};
use peniko::{ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageSampler};
use plico::{Bitmap, ImageAsset};
use plico_renderer::{
    Scene, SemanticNode, SemanticRole, corner_shape::corner_shape, image::RasterImage,
    style::CornerRadii,
};

use super::{image_flight::SharedImage, picture_motion::PictureMotion};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::BoxStyle,
    ui::Ui,
    widget::{BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Size, Widget, WidgetSpec},
};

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

fn paint_image_data(
    scene: &mut Scene,
    image_data: &ImageData,
    style: &BoxStyle,
    cover: bool,
    rect: Rect,
    alpha: f32,
) {
    let iw = f64::from(image_data.width);
    let ih = f64::from(image_data.height);
    if iw <= 0. || ih <= 0. {
        return;
    }
    let rw = rect.width();
    let rh = rect.height();
    let scale = if cover {
        (rw / iw).max(rh / ih)
    } else {
        (rw / iw).min(rh / ih)
    };
    let dw = iw * scale;
    let dh = ih * scale;
    let dx = rect.x0 + (rw - dw) * 0.5;
    let dy = rect.y0 + (rh - dh) * 0.5;

    let content = Rect::new(dx, dy, dx + dw, dy + dh);
    paint_image_rects(scene, image_data, style, rect, content, alpha);
}

fn paint_image_rects(
    scene: &mut Scene,
    image_data: &ImageData,
    style: &BoxStyle,
    rect: Rect,
    content: Rect,
    alpha: f32,
) {
    let clip = corner_shape(
        rect,
        CornerRadii::uniform(style.radius),
        style.corner_smoothing,
    );
    scene.push_clip_layer(Affine::IDENTITY, &clip);
    let transform = Affine::translate(content.origin().to_vec2())
        * Affine::scale_non_uniform(
            content.width() / f64::from(image_data.width),
            content.height() / f64::from(image_data.height),
        );
    scene.draw_image(
        ImageBrush {
            image: image_data,
            sampler: ImageSampler {
                alpha,
                ..ImageSampler::default()
            },
        },
        transform,
    );
    scene.pop_layer();
}

pub struct BitmapWidget {
    bitmap: Bitmap,
    image_data: ImageData,
    style: BoxStyle,
    cover: bool,
}

impl Widget for BitmapWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style
            .to_taffy_flex(crate::style::FlexDirection::Column)
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let [bw, bh] = self.bitmap.dimensions();
        self.style.resolve_size(constraints, bw as f32, bh as f32)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        paint_image_data(
            scene,
            &self.image_data,
            &self.style,
            self.cover,
            cx.rect(),
            1.,
        );
    }

    crate::impl_widget_any!();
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
        let image_data = make_image_data(self.bitmap);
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
            widget.image_data = make_image_data(self.bitmap);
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

pub struct ImageAssetWidget {
    identity: (usize, usize),
    image_data: Option<ImageData>,
    motion: PictureMotion<ImageData>,
    shared: Option<SharedImage>,
    shared_revision: u64,
    label: Option<String>,
    style: BoxStyle,
    cover: bool,
}

impl ImageAssetWidget {
    fn decode_asset(asset: &ImageAsset) -> Option<ImageData> {
        RasterImage::decode(asset.data())
            .ok()
            .map(|img| img.brush().image.clone())
    }
}

impl Widget for ImageAssetWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style
            .to_taffy_flex(crate::style::FlexDirection::Column)
    }

    fn tracks_world_rect(&self) -> bool {
        self.shared.is_some()
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let (iw, ih) = self
            .image_data
            .as_ref()
            .map_or((0., 0.), |d| (d.width as f32, d.height as f32));
        self.style.resolve_size(constraints, iw, ih)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if let Some(shared) = &self.shared
            && let Some(data) = &self.image_data
            && let Some((clip, content)) =
                shared.sample(cx, [data.width as f32, data.height as f32], self.cover)
        {
            let mut flight = Scene::new();
            paint_image_rects(&mut flight, data, &self.style, clip, content, 1.);
            cx.paint_image_flight(flight);
            return;
        }
        self.motion.paint(
            cx,
            scene,
            self.image_data.as_ref(),
            false,
            |scene, data, bounds, alpha, _| {
                paint_image_data(scene, data, &self.style, self.cover, bounds, alpha);
            },
        );
    }

    fn accessibility(&self, _: &crate::AccessCx<'_>, node: &mut SemanticNode) {
        if let Some(label) = &self.label {
            node.role = SemanticRole::Image;
            node.label = Some(label.clone());
        }
    }

    crate::impl_widget_any!();
}

/// Owned encoded image asset builder (decodes & caches once per asset).
#[must_use = "call .show(ui) to render"]
pub struct ImageView<'a> {
    key: Option<Key>,
    asset: &'a ImageAsset,
    style: BoxStyle,
    cover: bool,
    label: Option<String>,
    shared: Option<SharedImage>,
    animate: bool,
    now: Duration,
}

impl<'a> ImageView<'a> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn cover(mut self, cover: bool) -> Self {
        self.cover = cover;
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Crossfade replacements using the window clock.
    pub fn content_transition(mut self) -> Self {
        self.animate = true;
        self
    }

    /// Draw using the shared picture's window-space presentation.
    pub fn shared_element(mut self, shared: &SharedImage) -> Self {
        self.shared = Some(shared.clone());
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) {
        self.show_id(ui);
    }

    /// Mount the image and return its layout identity for geometry queries.
    #[track_caller]
    pub fn show_id(mut self, ui: &mut Ui<'_>) -> crate::NodeId {
        self.now = ui.now();
        ui.widget(self).0
    }
}

impl WidgetSpec for ImageView<'_> {
    type Widget = ImageAssetWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let data = self.asset.data();
        (
            ImageAssetWidget {
                identity: (data.as_ptr() as usize, data.len()),
                image_data: ImageAssetWidget::decode_asset(self.asset),
                motion: PictureMotion::default(),
                shared_revision: self.shared.as_ref().map_or(0, SharedImage::revision),
                shared: self.shared,
                label: self.label,
                style: self.style,
                cover: self.cover,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let data = self.asset.data();
        let id = (data.as_ptr() as usize, data.len());
        if widget.identity != id {
            widget.identity = id;
            let old = std::mem::replace(
                &mut widget.image_data,
                ImageAssetWidget::decode_asset(self.asset),
            );
            widget.motion.replace(old, self.animate.then_some(self.now));
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        let revision = self.shared.as_ref().map_or(0, SharedImage::revision);
        if widget.shared != self.shared || widget.shared_revision != revision {
            widget.shared = self.shared;
            widget.shared_revision = revision;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style || widget.cover != self.cover {
            widget.style = self.style;
            widget.cover = self.cover;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

/// Declare an encoded image asset (PNG/JPEG/WebP/GIF/BMP; decoded and cached on mount).
#[inline]
pub fn image(asset: &ImageAsset) -> ImageView<'_> {
    ImageView {
        key: None,
        asset,
        style: BoxStyle::default(),
        cover: false,
        label: None,
        shared: None,
        animate: false,
        now: Duration::ZERO,
    }
}
