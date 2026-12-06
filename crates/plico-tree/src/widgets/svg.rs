//! Owned `svg(...)`, `icon(...)`, and `svg_source(...)` builders caching parsed `plico_renderer::svg::SvgImage`.

use std::borrow::Cow;
use std::hash::Hash;

use kurbo::Affine;
use plico::SvgAsset;
use plico_renderer::{Scene, svg::SvgImage};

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
    color: Color,
    cached_rgb: u32,
    cached_image: Option<SvgImage>,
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

    fn ensure_image(&mut self, rgb: u32) {
        if self.cached_image.is_none() || self.cached_rgb != rgb {
            self.cached_rgb = rgb;
            self.cached_image = SvgImage::parse_with_current_color(&self.source, rgb).ok();
        }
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

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let rgb = cx.theme().resolve(self.color);
        self.ensure_image(rgb);
        let w = if self.width_full && constraints.max.width.is_finite() {
            constraints.max.width
        } else {
            self.width
        };
        constraints.constrain(Size::new(w, self.height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let Some(img) = &self.cached_image else {
            return;
        };
        let [iw, ih] = img.size();
        if iw <= 0. || ih <= 0. {
            return;
        }
        let rect = cx.rect();
        let sx = rect.width() / f64::from(iw);
        let sy = rect.height() / f64::from(ih);
        let transform = Affine::translate((rect.x0, rect.y0)) * Affine::scale_non_uniform(sx, sy);
        scene.draw_svg(img.document().clone(), transform);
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
    color: Color,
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

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) {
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
                color: self.color,
                cached_rgb: 0,
                cached_image: None,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.source.as_ref() != self.source.as_ref() {
            widget.source = Cow::Owned(self.source.into_owned());
            widget.cached_image = None;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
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
        if widget.color != self.color {
            widget.color = self.color;
            widget.cached_image = None;
            dirty |= DirtyFlags::PAINT;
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
        color: Color::Foreground,
    }
}

/// Declare a themed icon (defaults to 16×16 in `Color::Foreground`).
#[inline]
pub fn icon(asset: &SvgAsset) -> Svg<'static> {
    svg(asset)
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
        color: Color::Foreground,
    }
}
