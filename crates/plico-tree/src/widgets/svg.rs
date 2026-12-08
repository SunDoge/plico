//! Owned `svg(...)`, `icon(...)`, and `svg_source(...)` builders caching parsed `plico_renderer::svg::SvgImage`.

use std::{borrow::Cow, cell::RefCell, hash::Hash, sync::Arc, time::Duration};

use kurbo::Affine;
use plico::{ImageFit, ImagePlacement, SvgAsset};
use plico_renderer::{
    PictureSource, Scene, SemanticNode, SemanticRole, corner_shape::corner_shape,
    style::CornerRadii, svg::SvgImage,
};

use super::{image::picture_placement_methods, picture_motion::PictureMotion};

use crate::{
    key::Key,
    style::{Color, Theme, resolve_color},
    ui::Ui,
    widget::{BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Size, Widget, WidgetSpec},
};

pub struct SvgWidget {
    source: Arc<str>,
    uses_current_color: bool,
    size: Option<[f32; 2]>,
    width_full: bool,
    placement: ImagePlacement,
    radius: f32,
    color: Color,
    cache: RefCell<Option<CachedSvg>>,
    motion: PictureMotion<SvgImage>,
    label: Option<String>,
    icon: bool,
}

struct CachedSvg {
    color: Option<u32>,
    parsed: Result<SvgImage, Arc<str>>,
}

impl SvgWidget {
    fn color_key(&self, theme: &Theme) -> Option<u32> {
        (self.uses_current_color && !self.icon).then(|| theme.resolve(self.color))
    }

    pub(crate) fn parse_error(&self, theme: &Theme) -> Option<(Option<u32>, Arc<str>)> {
        let color = self.color_key(theme);
        let cache = self.cache.borrow();
        let cached = cache.as_ref().filter(|cached| cached.color == color)?;
        Some((color, Arc::clone(cached.parsed.as_ref().err()?)))
    }

    pub fn markup(&self) -> &str {
        &self.source
    }

    pub fn fixed_size(&self) -> Option<[f32; 2]> {
        if self.width_full {
            return None;
        }
        self.size.or_else(|| {
            let cache = self.cache.borrow();
            Some(cache.as_ref()?.parsed.as_ref().ok()?.size())
        })
    }

    pub fn foreground(&self) -> Color {
        self.color
    }
}

impl Widget for SvgWidget {
    fn taffy_style(&self) -> taffy::Style {
        let [width, height] = self.size.map_or([taffy::Dimension::auto(); 2], |size| {
            size.map(taffy::Dimension::length)
        });
        taffy::Style {
            size: taffy::Size {
                width: if self.width_full {
                    taffy::Dimension::percent(1.)
                } else {
                    width
                },
                height,
            },
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let [mut width, height] = if let Some(size) = self.size {
            size
        } else {
            let color = self.color_key(cx.theme());
            let cache = self.cache.get_mut();
            if cache.as_ref().is_none_or(|cached| cached.color != color) {
                *cache = Some(CachedSvg {
                    color,
                    parsed: cx.tree.svg_cache.parse(&self.source, color),
                });
            }
            cache
                .as_ref()
                .and_then(|cached| cached.parsed.as_ref().ok())
                .map_or([0.; 2], SvgImage::size)
        };
        if self.width_full && constraints.max.width.is_finite() {
            width = constraints.max.width;
        }
        constraints.constrain(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let color = self.color_key(cx.theme());
        let tint = self.icon.then(|| resolve_color(cx.theme(), self.color));
        let mut cache = self.cache.borrow_mut();
        if cache.as_ref().is_none_or(|cached| cached.color != color) {
            *cache = Some(CachedSvg {
                color,
                parsed: cx.tree.svg_cache.parse(&self.source, color),
            });
        }
        let current = cache
            .as_ref()
            .and_then(|cached| cached.parsed.as_ref().ok());
        self.motion.paint(
            cx,
            scene,
            current,
            self.icon,
            |scene, img, rect, alpha, transform| {
                let size = img.size();
                let Some(content) = self.placement.destination(rect, size) else {
                    return;
                };
                let visible = rect.intersect(content);
                if visible.width() <= 0. || visible.height() <= 0. {
                    return;
                }
                let clipped = visible != content || self.radius > 0.;
                if clipped {
                    let clip = corner_shape(visible, CornerRadii::uniform(self.radius), 1.);
                    scene.push_clip_layer(transform, &clip);
                }
                if alpha < 1. {
                    scene.push_layer(
                        peniko::BlendMode::default(),
                        alpha,
                        transform,
                        &visible,
                        None,
                    );
                }
                let placed = transform
                    * Affine::translate(content.origin().to_vec2())
                    * Affine::scale_non_uniform(
                        content.width() / f64::from(size[0]),
                        content.height() / f64::from(size[1]),
                    );
                let document = img.document().clone();
                if tint.is_some() || self.placement.grayscale || self.placement.rotation_ticks != 0
                {
                    let source = if self.placement.rotation_ticks == 0 {
                        PictureSource::Svg(document)
                    } else {
                        PictureSource::RotatedSvg(document, self.placement.rotation_ticks)
                    };
                    scene.draw_filtered_picture(source, placed, tint, self.placement.grayscale);
                } else {
                    scene.draw_svg(document, placed);
                }
                if alpha < 1. {
                    scene.pop_layer();
                }
                if clipped {
                    scene.pop_layer();
                }
            },
        );
    }

    fn accessibility(&self, _: &crate::AccessCx<'_>, node: &mut SemanticNode) {
        if let Some(label) = self.label.as_ref().filter(|label| !label.is_empty()) {
            node.role = SemanticRole::Image;
            node.label = Some(label.clone());
        }
    }

    crate::impl_widget_any!();
}

/// Owned SVG / icon builder.
#[must_use = "call .show(ui) to render"]
pub struct Svg<'t> {
    key: Option<Key>,
    source: Cow<'t, str>,
    size: Option<[f32; 2]>,
    width_full: bool,
    placement: ImagePlacement,
    radius: f32,
    color: Option<Color>,
    font_size: Option<f32>,
    label: Option<String>,
    animate: bool,
    now: Duration,
    icon: bool,
}

impl<'t> Svg<'t> {
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Some([width, height]);
        self
    }

    /// Use this font size when an icon has no explicit dimensions.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = (size.is_finite() && size > 0.).then_some(size);
        self
    }

    pub fn width_full(mut self) -> Self {
        self.width_full = true;
        self
    }

    picture_placement_methods!();

    /// Clip rounded corners to the visible portion of the artwork.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.);
        self
    }

    /// Rotate artwork about its center without changing its layout bounds.
    pub fn rotate(mut self, degrees: f32) -> Self {
        if degrees.is_finite() {
            self.placement.rotation_ticks = (degrees.rem_euclid(360.) * 16.).round() as u16 % 5760;
        }
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Crossfade replacements. Icons also scale about their center.
    pub fn content_transition(mut self) -> Self {
        self.animate = true;
        self
    }

    pub fn show(mut self, ui: &mut Ui<'_>) {
        self.now = ui.now();
        if self.icon {
            self.color.get_or_insert(ui.label_style.color);
            if self.size.is_none() {
                let height = self.font_size.unwrap_or(ui.label_style.font_size);
                let aspect = ui
                    .tree
                    .svg_cache
                    .parse(&self.source, None)
                    .ok()
                    .map_or(1., |svg| {
                        let [width, height] = svg.size();
                        width / height
                    });
                self.size = Some([height * aspect, height]);
            }
        }
        let _ = ui.widget(self);
    }
}

impl WidgetSpec for Svg<'_> {
    type Widget = SvgWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SvgWidget {
                uses_current_color: self.source.contains("currentColor"),
                source: Arc::from(self.source),
                size: self.size,
                width_full: self.width_full,
                placement: self.placement,
                radius: self.radius,
                color: self.color.unwrap_or(Color::Foreground),
                cache: RefCell::default(),
                motion: PictureMotion::default(),
                label: self.label,
                icon: self.icon,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.source.as_ref() != self.source.as_ref() {
            widget.uses_current_color = self.source.contains("currentColor");
            widget.source = Arc::from(self.source);
            let old = widget
                .cache
                .get_mut()
                .take()
                .and_then(|cached| cached.parsed.ok());
            widget.motion.replace(old, self.animate.then_some(self.now));
            dirty |= DirtyFlags::PAINT;
            if self.size.is_none() {
                dirty |= DirtyFlags::LAYOUT;
            }
        }
        if widget.size != self.size || widget.width_full != self.width_full {
            widget.size = self.size;
            widget.width_full = self.width_full;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        let color = self.color.unwrap_or(Color::Foreground);
        if widget.color != color || widget.icon != self.icon {
            widget.color = color;
            widget.icon = self.icon;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.placement != self.placement || widget.radius != self.radius {
            widget.placement = self.placement;
            widget.radius = self.radius;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, ())
    }
}

/// Declare an embedded SVG asset.
#[inline]
pub fn svg(asset: &SvgAsset) -> Svg<'static> {
    Svg {
        key: None,
        source: Cow::Borrowed(asset.source()),
        size: None,
        width_full: false,
        placement: ImagePlacement {
            fit: ImageFit::FillBox,
            ..ImagePlacement::default()
        },
        radius: 0.,
        color: None,
        font_size: None,
        label: None,
        animate: false,
        now: Duration::ZERO,
        icon: false,
    }
}

/// Declare an icon in the inherited foreground, sized to the inherited font height.
#[inline]
pub fn icon(asset: &SvgAsset) -> Svg<'static> {
    Svg {
        icon: true,
        placement: ImagePlacement::default(),
        ..svg(asset)
    }
}

/// Declare a dynamic SVG from raw SVG markup (e.g., sparklines or charts).
#[inline]
pub fn svg_source<'t>(source: impl Into<Cow<'t, str>>) -> Svg<'t> {
    Svg {
        key: None,
        source: source.into(),
        size: None,
        width_full: false,
        placement: ImagePlacement {
            fit: ImageFit::FillBox,
            ..ImagePlacement::default()
        },
        radius: 0.,
        color: None,
        font_size: None,
        label: None,
        animate: false,
        now: Duration::ZERO,
        icon: false,
    }
}
