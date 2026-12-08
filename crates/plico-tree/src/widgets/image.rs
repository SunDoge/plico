//! Owned `bitmap(...)` and `image(...)` raster widgets rendering `plico::Bitmap`
//! and `plico::ImageAsset` with shared zero-copy `peniko::ImageData` painting.

use std::{hash::Hash, time::Duration};

use kurbo::{Affine, Rect};
use peniko::{ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageSampler};
use plico::{
    Bitmap, ImageAsset, ImageFit, ImagePlacement,
    widgets::{NetImageOptions, NetImageSource, image_fade_opacity},
};
use plico_renderer::{
    PictureSource, Scene, SemanticNode, SemanticRole,
    corner_shape::corner_shape,
    image::{DecodeLimits, RasterImage},
    style::CornerRadii,
    svg::SvgImage,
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
    placement: ImagePlacement,
    rect: Rect,
    alpha: f32,
) {
    let art = [image_data.width as f32, image_data.height as f32];
    if let Some(content) = placement.destination(rect, art) {
        paint_image_rects(
            scene,
            image_data,
            style,
            rect,
            content,
            alpha,
            placement.grayscale,
        );
    }
}

fn paint_image_rects(
    scene: &mut Scene,
    image_data: &ImageData,
    style: &BoxStyle,
    rect: Rect,
    content: Rect,
    alpha: f32,
    grayscale: bool,
) {
    let visible = rect.intersect(content);
    if visible.width() <= 0. || visible.height() <= 0. {
        return;
    }
    let clipped = visible != content || style.radius > 0.;
    if clipped {
        let clip = corner_shape(
            visible,
            CornerRadii::uniform(style.radius),
            style.corner_smoothing,
        );
        scene.push_clip_layer(Affine::IDENTITY, &clip);
    }
    let transform = Affine::translate(content.origin().to_vec2())
        * Affine::scale_non_uniform(
            content.width() / f64::from(image_data.width),
            content.height() / f64::from(image_data.height),
        );
    let brush = ImageBrush {
        image: image_data,
        sampler: ImageSampler {
            alpha,
            ..ImageSampler::default()
        },
    };
    if grayscale {
        scene.draw_grayscale_picture(PictureSource::Bitmap(brush.to_owned()), transform);
    } else {
        scene.draw_image(brush, transform);
    }
    if clipped {
        scene.pop_layer();
    }
}

macro_rules! picture_placement_methods {
    () => {
        /// Scale or crop the artwork within its layout bounds.
        pub fn fit(mut self, fit: plico::ImageFit) -> Self {
            self.placement.fit = fit;
            self
        }

        /// Set the placement of the artwork within its layout bounds.
        pub fn object_position(mut self, x: f32, y: f32) -> Self {
            self.placement.position = [x, y];
            self
        }

        /// Convert the sampled colors to grayscale while preserving alpha.
        pub fn grayscale(mut self, grayscale: bool) -> Self {
            self.placement.grayscale = grayscale;
            self
        }
    };
}

pub(super) use picture_placement_methods;

pub struct BitmapWidget {
    bitmap: Bitmap,
    image_data: ImageData,
    label: Option<String>,
    style: BoxStyle,
    placement: ImagePlacement,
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
            self.placement,
            cx.rect(),
            1.,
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

/// Owned raster bitmap builder.
#[must_use = "call .show(ui) to render"]
pub struct BitmapView<'a> {
    key: Option<Key>,
    bitmap: &'a Bitmap,
    label: Option<String>,
    style: BoxStyle,
    placement: ImagePlacement,
}

impl<'a> BitmapView<'a> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    picture_placement_methods!();

    pub fn cover(self, cover: bool) -> Self {
        self.fit(if cover {
            ImageFit::Cover
        } else {
            ImageFit::Contain
        })
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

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
                label: self.label,
                style: self.style,
                placement: self.placement,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.bitmap != *self.bitmap {
            if widget.bitmap.dimensions() != self.bitmap.dimensions() {
                dirty |= DirtyFlags::LAYOUT;
            }
            widget.bitmap = self.bitmap.clone();
            widget.image_data = make_image_data(self.bitmap);
            dirty |= DirtyFlags::PAINT;
        }
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.placement != self.placement {
            widget.placement = self.placement;
            dirty |= DirtyFlags::PAINT;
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
        label: None,
        style: BoxStyle::default(),
        placement: ImagePlacement::default(),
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
    placement: ImagePlacement,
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
                shared.sample(cx, [data.width as f32, data.height as f32], self.placement)
        {
            let mut flight = Scene::new();
            paint_image_rects(
                &mut flight,
                data,
                &self.style,
                clip,
                content,
                1.,
                self.placement.grayscale,
            );
            cx.paint_image_flight(flight);
            return;
        }
        self.motion.paint(
            cx,
            scene,
            self.image_data.as_ref(),
            false,
            |scene, data, bounds, alpha, _| {
                paint_image_data(scene, data, &self.style, self.placement, bounds, alpha);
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
    placement: ImagePlacement,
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

    picture_placement_methods!();

    pub fn cover(self, cover: bool) -> Self {
        self.fit(if cover {
            ImageFit::Cover
        } else {
            ImageFit::Contain
        })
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

    pub fn show(self, ui: &mut Ui<'_>) {
        self.show_id(ui);
    }

    /// Mount the image and return its layout identity for geometry queries.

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
                placement: self.placement,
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
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.placement != self.placement {
            widget.placement = self.placement;
            dirty |= DirtyFlags::PAINT;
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
        placement: ImagePlacement::default(),
        label: None,
        shared: None,
        animate: false,
        now: Duration::ZERO,
    }
}

enum DecodedNetImage {
    Raster(ImageData),
    Svg(SvgImage),
}

impl DecodedNetImage {
    fn decode(asset: &ImageAsset, max_side: u32) -> Option<Self> {
        let bytes = asset.data();
        if let Ok(text) = std::str::from_utf8(bytes) {
            let trimmed = text.trim_start();
            if (trimmed.starts_with("<svg") || trimmed.starts_with("<?xml"))
                && let Ok(svg) = SvgImage::parse(text)
            {
                return Some(Self::Svg(svg));
            }
        }
        let max_side = if max_side == 0 { 2048 } else { max_side };
        if let Ok(raster) =
            RasterImage::decode_scaled_with_limits(bytes, DecodeLimits::default(), max_side)
        {
            return Some(Self::Raster(raster.brush().image.clone()));
        }
        std::str::from_utf8(bytes)
            .ok()
            .and_then(|text| SvgImage::parse(text).ok())
            .map(Self::Svg)
    }

    fn size(&self) -> (f32, f32) {
        match self {
            Self::Raster(data) => (data.width as f32, data.height as f32),
            Self::Svg(svg) => {
                let [w, h] = svg.size();
                (w, h)
            }
        }
    }
}

pub struct NetImageWidget {
    source_key: Option<(usize, usize, u32)>,
    decoded: Option<DecodedNetImage>,
    options: NetImageOptions,
    opacity: f32,
    label: Option<String>,
    style: BoxStyle,
}

impl Widget for NetImageWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style
            .to_taffy_flex(crate::style::FlexDirection::Column)
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let (iw, ih) = self
            .decoded
            .as_ref()
            .map_or((0., 0.), DecodedNetImage::size);
        self.style.resolve_size(constraints, iw, ih)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        if rect.width() <= 0. || rect.height() <= 0. {
            return;
        }
        let Some(decoded) = &self.decoded else {
            let shape = corner_shape(
                rect,
                CornerRadii::uniform(self.style.radius),
                self.style.corner_smoothing,
            );
            let rgb = cx.theme().resolve(self.options.placeholder);
            let color = peniko::Color::from_rgb8(
                ((rgb >> 16) & 255) as u8,
                ((rgb >> 8) & 255) as u8,
                (rgb & 255) as u8,
            );
            scene.fill(peniko::Fill::NonZero, Affine::IDENTITY, color, None, &shape);
            return;
        };
        let placement = ImagePlacement {
            fit: self.options.fit,
            ..ImagePlacement::default()
        };
        match decoded {
            DecodedNetImage::Raster(data) => {
                paint_image_data(scene, data, &self.style, placement, rect, self.opacity);
            }
            DecodedNetImage::Svg(svg) => {
                let size = svg.size();
                let Some(content) = placement.destination(rect, size) else {
                    return;
                };
                let clip = corner_shape(
                    rect,
                    CornerRadii::uniform(self.style.radius),
                    self.style.corner_smoothing,
                );
                scene.push_clip_layer(Affine::IDENTITY, &clip);
                if self.opacity < 1. {
                    scene.push_layer(
                        peniko::BlendMode::default(),
                        self.opacity,
                        Affine::IDENTITY,
                        &rect,
                        None,
                    );
                }
                let transform = Affine::translate(content.origin().to_vec2())
                    * Affine::scale_non_uniform(
                        content.width() / f64::from(size[0]),
                        content.height() / f64::from(size[1]),
                    );
                scene.draw_svg(svg.document().clone(), transform);
                if self.opacity < 1. {
                    scene.pop_layer();
                }
                scene.pop_layer();
            }
        }
    }

    fn accessibility(&self, _: &crate::AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Image;
        if let Some(label) = &self.label {
            node.label = Some(label.clone());
        }
    }

    crate::impl_widget_any!();
}

/// Owned network-image builder supporting placeholders, bounded bitmap decoding,
/// intrinsic-size SVGs, and linear arrival fade-in.
#[must_use = "call .show(ui) to render"]
pub struct NetImage<'a> {
    key: Option<Key>,
    source: Option<NetImageSource<'a>>,
    options: NetImageOptions,
    opacity: f32,
    label: Option<String>,
    style: BoxStyle,
}

impl<'a> NetImage<'a> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn show(mut self, ui: &mut Ui<'_>) {
        let opacity = self
            .source
            .and_then(|loaded| loaded.arrived_at)
            .filter(|_| !self.options.no_fade)
            .map_or(1., |start| {
                let age = ui.now().saturating_sub(start);
                image_fade_opacity(age)
            });
        if opacity < 1. {
            ui.request_animation_frame();
        }
        self.opacity = opacity;
        let _ = ui.widget(self);
    }
}

impl WidgetSpec for NetImage<'_> {
    type Widget = NetImageWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let source_key = self.source.map(|s| {
            let bytes = s.asset.data();
            (bytes.as_ptr() as usize, bytes.len(), self.options.max_side)
        });
        let decoded = self
            .source
            .and_then(|s| DecodedNetImage::decode(s.asset, self.options.max_side));
        (
            NetImageWidget {
                source_key,
                decoded,
                options: self.options,
                opacity: self.opacity,
                label: self.label,
                style: self.style,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let source_key = self.source.map(|s| {
            let bytes = s.asset.data();
            (bytes.as_ptr() as usize, bytes.len(), self.options.max_side)
        });
        if widget.source_key != source_key {
            widget.source_key = source_key;
            widget.decoded = self
                .source
                .and_then(|s| DecodedNetImage::decode(s.asset, self.options.max_side));
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.options.placeholder != self.options.placeholder
            || widget.options.fit != self.options.fit
            || widget.options.max_side != self.options.max_side
            || widget.options.no_fade != self.options.no_fade
        {
            widget.options = self.options;
            dirty |= DirtyFlags::PAINT;
        }
        if (widget.opacity - self.opacity).abs() > f32::EPSILON {
            widget.opacity = self.opacity;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

/// Present a host-loaded picture or its placeholder with the same layout and image role.
#[inline]
pub fn net_image<'a>(source: Option<NetImageSource<'a>>, options: NetImageOptions) -> NetImage<'a> {
    NetImage {
        key: None,
        source,
        options,
        opacity: 1.,
        label: None,
        style: BoxStyle::default(),
    }
}
