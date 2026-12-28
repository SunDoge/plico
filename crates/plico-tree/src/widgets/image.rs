//! Owned `bitmap(...)` and `image(...)` raster widgets rendering `plico::Bitmap`
//! and `plico::ImageAsset` with shared zero-copy `peniko::ImageData` painting.

use crate::widget::prelude::*;

use peniko::{ImageAlphaType, ImageBrushRef, ImageData};
use plico::{
    Bitmap, ImageAsset, ImageFit, ImagePlacement,
    widgets::{NetImageOptions, NetImageSource, image_fade_opacity},
};
use plico_renderer::{PictureSource, svg::SvgImage};

use super::{image_flight::SharedImage, picture_motion::PictureMotion};

fn make_image_data(bitmap: &Bitmap) -> ImageData {
    let [width, height] = bitmap.dimensions();
    plico_renderer::image::rgba8_image([width, height], ImageAlphaType::Alpha, bitmap.pixel_blob())
}

pub(super) fn picture_transform(transform: Affine, content: Rect, [w, h]: [f64; 2]) -> Affine {
    transform
        * Affine::translate(content.origin().to_vec2())
        * Affine::scale_non_uniform(content.width() / w, content.height() / h)
}

pub(super) fn bitmap_transform(image: &ImageData, content: Rect) -> Affine {
    picture_transform(
        Affine::IDENTITY,
        content,
        [f64::from(image.width), f64::from(image.height)],
    )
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
        let clip = style.contour(visible).shape();
        scene.push_clip(&clip);
    }
    let transform = bitmap_transform(image_data, content);
    let brush = ImageBrushRef::from(image_data).with_alpha(alpha);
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
        plico::builder_setters! {
            /// Scale or crop the artwork within its layout bounds.
            fit(fit: plico::ImageFit) => placement.fit = fit;
            /// Position the artwork within its layout bounds.
            object_position(x: f32, y: f32) => placement.position = [x, y];
            /// Convert sampled colors to grayscale while preserving alpha.
            grayscale(enabled: bool) => placement.grayscale = enabled;
        }
    };
}

macro_rules! picture_identity_methods {
    () => {
        plico::builder_setters! {
            key(key: impl std::hash::Hash) => key = Some(Key::of(key));
            aria_label(label: impl Into<String>) => label = Some(label.into());
        }
    };
}

macro_rules! raster_placement_methods {
    () => {
        picture_identity_methods!();
        picture_placement_methods!();

        pub fn cover(self, cover: bool) -> Self {
            self.fit(if cover {
                ImageFit::Cover
            } else {
                ImageFit::Contain
            })
        }
    };
}

pub(super) use {picture_identity_methods, picture_placement_methods};

pub struct BitmapWidget {
    bitmap: Bitmap,
    image_data: ImageData,
    label: Option<String>,
    style: BoxStyle,
    placement: ImagePlacement,
}

impl Widget for BitmapWidget {
    crate::widget::impl_taffy_box_style!(Column);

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

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        if let Some(label) = &self.label {
            node.set_role_and_label(SemanticRole::Image, label);
        }
    }
}

/// Owned raster bitmap builder.
#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(bitmap)]
pub struct BitmapView<'a> {
    key: Option<Key>,
    bitmap: &'a Bitmap,
    label: Option<String>,
    style: BoxStyle,
    placement: ImagePlacement,
}

impl<'a> BitmapView<'a> {
    raster_placement_methods!();
}

leaf_component!(styled BitmapView<'_>);

impl WidgetSpec for BitmapView<'_> {
    crate::widget::keyed_spec!(BitmapWidget => ());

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
            dirty |=
                DirtyFlags::LAYOUT.only_if(widget.bitmap.dimensions() != self.bitmap.dimensions());
            widget.bitmap = self.bitmap.clone();
            widget.image_data = make_image_data(self.bitmap);
            dirty |= DirtyFlags::PAINT;
        }
        dirty |= widget.style.update(self.style) | update_fields!(widget, self, ACCESS => label);
        dirty |= update_fields!(widget, self, PAINT => placement);
        (dirty, ())
    }
}

/// Declare a decoded RGBA raster bitmap.
#[inline]
pub fn bitmap(frame: &Bitmap) -> BitmapView<'_> {
    BitmapView::with_defaults(frame)
}

// Hold the source as long as its decoded pixels are cached. Comparing two live
// slices is constant time and prevents allocator address reuse across frames.
fn same_source(a: &ImageAsset, b: &ImageAsset) -> bool {
    std::ptr::eq(a.data(), b.data())
}

pub struct ImageAssetWidget {
    asset: ImageAsset,
    image_data: Option<ImageData>,
    pending_decode: bool,
    motion: PictureMotion<ImageData>,
    shared: Option<SharedImage>,
    shared_revision: u64,
    label: Option<String>,
    style: BoxStyle,
    placement: ImagePlacement,
}

mod decode_cache;
pub(crate) use decode_cache::DecodeCache;

impl Widget for ImageAssetWidget {
    crate::widget::impl_taffy_box_style!(Column);

    fn tracks_world_rect(&self) -> bool {
        self.shared.is_some()
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        if std::mem::take(&mut self.pending_decode) {
            self.image_data = cx.tree.image_cache.decode(&self.asset, 0);
        }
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

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        if let Some(label) = &self.label {
            node.set_role_and_label(SemanticRole::Image, label);
        }
    }
}

/// Borrow an image for declaration. The mounted widget shares its source bytes.
#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(asset)]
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

    raster_placement_methods!();

    plico::builder_setters! {
        /// Crossfade replacements using the window clock.
        content_transition() => animate = true;
        /// Draw using the shared picture's window-space presentation.
        shared_element(shared: &SharedImage) => shared = Some(shared.clone());
    }

    pub fn show(self, ui: &mut Ui<'_>) {
        self.show_id(ui);
    }

    /// Mount the image and return its layout identity for geometry queries.
    pub fn show_id(mut self, ui: &mut Ui<'_>) -> NodeId {
        self.now = ui.now();
        ui.widget(self).0
    }
}

leaf_component!(ImageView<'_> => ());

impl WidgetSpec for ImageView<'_> {
    crate::widget::keyed_spec!(ImageAssetWidget => ());

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            ImageAssetWidget {
                asset: self.asset.clone(),
                image_data: None,
                pending_decode: true,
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
        if !same_source(&widget.asset, self.asset) {
            widget.asset = self.asset.clone();
            widget.pending_decode = true;
            let old = widget.image_data.take();
            widget.motion.replace(old, self.animate.then_some(self.now));
            dirty |= DirtyFlags::LAYOUT_PAINT;
        }
        let revision = self.shared.as_ref().map_or(0, SharedImage::revision);
        if widget.shared != self.shared || widget.shared_revision != revision {
            widget.shared = self.shared;
            widget.shared_revision = revision;
            dirty |= DirtyFlags::PAINT;
        }
        dirty |= widget.style.update(self.style) | update_fields!(widget, self, ACCESS => label);
        dirty |= update_fields!(widget, self, PAINT => placement);
        (dirty, ())
    }
}

/// Declare an encoded image asset (PNG/JPEG/WebP/GIF/BMP; decoded and cached on mount).
#[inline]
pub fn image(asset: &ImageAsset) -> ImageView<'_> {
    ImageView::with_defaults(asset)
}

enum DecodedNetImage {
    Raster(ImageData),
    Svg(SvgImage),
}

impl DecodedNetImage {
    fn decode(
        tree: &mut crate::tree::TreeInner,
        asset: &ImageAsset,
        max_side: u32,
    ) -> Option<Self> {
        let max_side = if max_side == 0 { 2048 } else { max_side };
        if let Some(data) = tree.image_cache.decode(asset, max_side) {
            return Some(Self::Raster(data));
        }
        tree.image_cache.network_svg(asset).map(Self::Svg)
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
    asset: Option<ImageAsset>,
    decoded: Option<DecodedNetImage>,
    pending_decode: bool,
    options: NetImageOptions,
    arrival: Option<Duration>,
    label: Option<String>,
    style: BoxStyle,
}

impl Widget for NetImageWidget {
    crate::widget::impl_taffy_box_style!(Column);

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        if std::mem::take(&mut self.pending_decode) {
            self.decoded = self
                .asset
                .as_ref()
                .and_then(|asset| DecodedNetImage::decode(cx.tree, asset, self.options.max_side));
        }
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
            let shape = self.style.contour(rect).shape();
            let [_, r, g, b] = cx.theme().resolve(self.options.placeholder).to_be_bytes();
            scene.fill_shape(peniko::Color::from_rgb8(r, g, b), &shape);
            return;
        };
        let placement = ImagePlacement {
            fit: self.options.fit,
            ..ImagePlacement::default()
        };
        let opacity = self
            .arrival
            .filter(|_| !cx.display_preferences().reduce_motion)
            .map_or(1., |start| {
                image_fade_opacity(cx.now().saturating_sub(start))
            });
        if opacity < 1. {
            cx.repaint_next_frame();
        }
        match decoded {
            DecodedNetImage::Raster(data) => {
                paint_image_data(scene, data, &self.style, placement, rect, opacity);
            }
            DecodedNetImage::Svg(svg) => {
                let size = svg.size();
                let Some(content) = placement.destination(rect, size) else {
                    return;
                };
                let clip = self.style.contour(rect).shape();
                scene.push_clip(&clip);
                scene.fade(opacity, Some(rect), |scene| {
                    let transform =
                        picture_transform(Affine::IDENTITY, content, size.map(f64::from));
                    scene.draw_svg(svg.document().clone(), transform);
                });
                scene.pop_layer();
            }
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Image;
        if let Some(label) = &self.label {
            node.label = Some(label.clone());
        }
    }
}

/// Owned network-image builder supporting placeholders, bounded bitmap decoding,
/// intrinsic-size SVGs, and linear arrival fade-in.
#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(source, options)]
pub struct NetImage<'a> {
    key: Option<Key>,
    source: Option<NetImageSource<'a>>,
    options: NetImageOptions,
    label: Option<String>,
    style: BoxStyle,
}

impl<'a> NetImage<'a> {
    picture_identity_methods!();

    fn arrival(&self) -> Option<Duration> {
        self.source?.arrived_at.filter(|_| !self.options.no_fade)
    }
}

leaf_component!(styled NetImage<'_>);

impl WidgetSpec for NetImage<'_> {
    crate::widget::keyed_spec!(NetImageWidget => ());

    fn mount(self) -> (Self::Widget, Self::Response) {
        let asset = self.source.map(|s| s.asset);
        (
            NetImageWidget {
                asset: asset.cloned(),
                decoded: None,
                pending_decode: true,
                options: self.options,
                arrival: self.arrival(),
                label: self.label,
                style: self.style,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let asset = self.source.map(|s| s.asset);
        let cached = match (&widget.asset, asset) {
            (Some(old), Some(new)) => {
                same_source(old, new) && widget.options.max_side == self.options.max_side
            }
            (None, None) => true,
            _ => false,
        };
        if !cached {
            widget.asset = asset.cloned();
            widget.decoded = None;
            widget.pending_decode = true;
            dirty |= DirtyFlags::LAYOUT_PAINT;
        }
        dirty.update(&mut widget.arrival, self.arrival(), DirtyFlags::PAINT);
        dirty |= update_fields!(widget, self, PAINT => options);
        dirty |= widget.style.update(self.style) | update_fields!(widget, self, ACCESS => label);
        (dirty, ())
    }
}

/// Present a host-loaded picture or its placeholder with the same layout and image role.
#[inline]
pub fn net_image<'a>(source: Option<NetImageSource<'a>>, options: NetImageOptions) -> NetImage<'a> {
    NetImage::with_defaults(source, options)
}
