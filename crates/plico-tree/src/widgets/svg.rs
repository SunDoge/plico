//! Owned `svg(...)` and `icon(...)` builders caching parsed `plico_renderer::svg::SvgImage`.

use std::any::Any;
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
    source: &'static str,
    width: f32,
    height: f32,
    color: Color,
    cached_rgb: u32,
    cached_image: Option<SvgImage>,
}

impl SvgWidget {
    fn ensure_image(&mut self, rgb: u32) {
        if self.cached_image.is_none() || self.cached_rgb != rgb {
            self.cached_rgb = rgb;
            self.cached_image = SvgImage::parse_with_current_color(self.source, rgb).ok();
        }
    }
}

impl Widget for SvgWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let rgb = cx.theme().resolve(self.color);
        self.ensure_image(rgb);
        constraints.constrain(Size::new(self.width, self.height))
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

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Owned SVG / icon builder.
#[must_use = "call .show(ui) to render"]
pub struct Svg {
    key: Option<Key>,
    source: &'static str,
    width: f32,
    height: f32,
    color: Color,
}

impl Svg {
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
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

impl WidgetSpec for Svg {
    type Widget = SvgWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SvgWidget {
                source: self.source,
                width: self.width,
                height: self.height,
                color: self.color,
                cached_rgb: 0,
                cached_image: None,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if !std::ptr::eq(widget.source, self.source) && widget.source != self.source {
            widget.source = self.source;
            widget.cached_image = None;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.width != self.width || widget.height != self.height {
            widget.width = self.width;
            widget.height = self.height;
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
pub fn svg(asset: &SvgAsset) -> Svg {
    Svg {
        key: None,
        source: asset.source(),
        width: 16.,
        height: 16.,
        color: Color::Foreground,
    }
}

/// Declare a themed icon (defaults to 16×16 in `Color::Foreground`).
#[inline]
pub fn icon(asset: &SvgAsset) -> Svg {
    svg(asset)
}
