//! Owned `svg(...)`, `icon(...)`, and `svg_source(...)` builders caching parsed `plico_renderer::svg::SvgImage`.

use std::{borrow::Cow, cell::RefCell, hash::Hash, time::Duration};

use kurbo::Affine;
use plico::SvgAsset;
use plico_renderer::{PictureSource, Scene, SemanticNode, SemanticRole, svg::SvgImage};

use super::picture_motion::PictureMotion;

use crate::{
    key::Key,
    style::Color,
    ui::Ui,
    widget::{BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Size, Widget, WidgetSpec},
};

pub struct SvgWidget {
    source: Cow<'static, str>,
    width: f32,
    height: f32,
    width_full: bool,
    rotation_ticks: u16,
    color: Color,
    cache: RefCell<Option<(u32, Option<SvgImage>)>>,
    motion: PictureMotion<SvgImage>,
    label: Option<String>,
    icon: bool,
}

impl SvgWidget {
    pub fn markup(&self) -> &str {
        &self.source
    }

    pub fn fixed_size(&self) -> Option<[f32; 2]> {
        (!self.width_full).then_some([self.width, self.height])
    }

    pub fn foreground(&self) -> Color {
        self.color
    }
}

impl Widget for SvgWidget {
    fn taffy_style(&self) -> taffy::Style {
        if self.width_full {
            taffy::Style {
                size: taffy::Size {
                    width: taffy::Dimension::percent(1.0),
                    height: taffy::Dimension::length(self.height),
                },
                ..taffy::Style::DEFAULT
            }
        } else {
            taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let w = if self.width_full && constraints.max.width.is_finite() {
            constraints.max.width
        } else {
            self.width
        };
        constraints.constrain(Size::new(w, self.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rgb = cx.theme().resolve(self.color);
        let mut cache = self.cache.borrow_mut();
        if cache
            .as_ref()
            .is_none_or(|(cached_rgb, _)| *cached_rgb != rgb)
        {
            *cache = Some((
                rgb,
                SvgImage::parse_with_current_color(&self.source, rgb).ok(),
            ));
        }
        let current = cache.as_ref().and_then(|(_, image)| image.as_ref());
        self.motion.paint(
            cx,
            scene,
            current,
            self.icon,
            |scene, img, rect, alpha, transform| {
                let [iw, ih] = img.size();
                if iw > 0. && ih > 0. && rect.width() > 0. && rect.height() > 0. {
                    let sx = rect.width() / f64::from(iw);
                    let sy = rect.height() / f64::from(ih);
                    let transform = transform
                        * Affine::translate((rect.x0, rect.y0))
                        * Affine::scale_non_uniform(sx, sy);
                    if alpha < 1. {
                        scene.push_layer(
                            peniko::BlendMode::default(),
                            alpha,
                            Affine::IDENTITY,
                            &rect,
                            None,
                        );
                    }
                    let document = img.document().clone();
                    if self.rotation_ticks == 0 {
                        scene.draw_svg(document, transform);
                    } else {
                        scene.draw_filtered_picture(
                            PictureSource::RotatedSvg(document, self.rotation_ticks),
                            transform,
                            None,
                            false,
                        );
                    }
                    if alpha < 1. {
                        scene.pop_layer();
                    }
                }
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

/// Owned SVG / icon builder.
#[must_use = "call .show(ui) to render"]
pub struct Svg<'t> {
    key: Option<Key>,
    source: Cow<'t, str>,
    width: f32,
    height: f32,
    width_full: bool,
    rotation_ticks: u16,
    color: Color,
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
        self.width = width;
        self.height = height;
        self
    }

    pub fn width_full(mut self) -> Self {
        self.width_full = true;
        self
    }

    /// Rotate artwork about its center without changing its layout bounds.
    pub fn rotate(mut self, degrees: f32) -> Self {
        if degrees.is_finite() {
            self.rotation_ticks = (degrees.rem_euclid(360.) * 16.).round() as u16 % 5760;
        }
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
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

    #[track_caller]
    pub fn show(mut self, ui: &mut Ui<'_>) {
        self.now = ui.now();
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
                source: Cow::Owned(self.source.into_owned()),
                width: self.width,
                height: self.height,
                width_full: self.width_full,
                rotation_ticks: self.rotation_ticks,
                color: self.color,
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
            widget.source = Cow::Owned(self.source.into_owned());
            let old = widget.cache.get_mut().take().and_then(|(_, image)| image);
            widget.motion.replace(old, self.animate.then_some(self.now));
            dirty |= DirtyFlags::PAINT;
        }
        if widget.width != self.width
            || widget.height != self.height
            || widget.width_full != self.width_full
        {
            widget.width = self.width;
            widget.height = self.height;
            widget.width_full = self.width_full;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.color != self.color || widget.icon != self.icon {
            widget.color = self.color;
            widget.icon = self.icon;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.rotation_ticks != self.rotation_ticks {
            widget.rotation_ticks = self.rotation_ticks;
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
        width: 16.,
        height: 16.,
        width_full: false,
        rotation_ticks: 0,
        color: Color::Foreground,
        label: None,
        animate: false,
        now: Duration::ZERO,
        icon: false,
    }
}

/// Declare a themed icon (defaults to 16×16 in `Color::Foreground`).
#[inline]
pub fn icon(asset: &SvgAsset) -> Svg<'static> {
    Svg {
        icon: true,
        ..svg(asset)
    }
}

/// Declare a dynamic SVG from raw SVG markup (e.g., sparklines or charts).
#[inline]
pub fn svg_source<'t>(source: impl Into<Cow<'t, str>>) -> Svg<'t> {
    Svg {
        key: None,
        source: source.into(),
        width: 16.,
        height: 16.,
        width_full: false,
        rotation_ticks: 0,
        color: Color::Foreground,
        label: None,
        animate: false,
        now: Duration::ZERO,
        icon: false,
    }
}
