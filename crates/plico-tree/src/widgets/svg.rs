//! Owned `svg(...)`, `icon(...)`, and `svg_source(...)` builders caching parsed `plico_renderer::svg::SvgImage`.

use std::{borrow::Cow, cell::RefCell, sync::Arc, time::Duration};

use kurbo::Affine;
use plico::{ImageFit, ImagePlacement, SvgAsset};
use plico_renderer::{
    PictureSource, Scene, SemanticNode, SemanticRole, corner_shape::corner_shape,
    style::CornerRadii, svg::SvgImage,
};

use super::{
    image::{picture_identity_methods, picture_placement_methods, update_picture_label},
    picture_motion::PictureMotion,
};

use crate::{
    key::Key,
    style::{Color, Theme, resolve_color},
    ui::Ui,
    widget::{BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Size, Widget, WidgetSpec},
};

/// Optional child icon for composite controls. Bind in the icon setter so
/// controls without icons do not link the SVG widget or its decoders.
#[derive(Clone, Copy)]
pub struct BoundIcon {
    asset: SvgAsset,
    mount: fn(&mut Ui<'_>, &SvgAsset, f32, Color),
}

impl BoundIcon {
    pub fn new(asset: &SvgAsset) -> Self {
        Self {
            asset: *asset,
            mount: |ui, asset, size, color| {
                icon(asset).size(size, size).color(color).show(ui);
            },
        }
    }

    pub fn show(self, ui: &mut Ui<'_>, size: f32, color: Color) {
        (self.mount)(ui, &self.asset, size, color);
    }
}

pub struct SvgWidget {
    source: Arc<str>,
    uses_current_color: bool,
    size: Option<[f32; 2]>,
    width_full: bool,
    placement: ImagePlacement,
    radius: f32,
    color: Color,
    cache: RetainedSvg,
    motion: PictureMotion<SvgImage>,
    spin: Option<Box<Spin>>,
    label: Option<String>,
    icon: bool,
}

struct Spin {
    start: Duration,
    period: Duration,
}

/// Each owner resets its document on source replacement. Resolve even failed
/// parses only once per color, sharing the parsed tree across mounted controls.
#[derive(Default)]
pub(super) struct RetainedSvg(RefCell<Option<CachedSvg>>);

impl RetainedSvg {
    pub(super) fn resolve(
        &self,
        shared: &mut plico_renderer::svg::SvgCache,
        source: &str,
        color: Option<u32>,
    ) -> Option<SvgImage> {
        let mut slot = self.0.borrow_mut();
        if slot.as_ref().is_none_or(|old| old.color != color) {
            *slot = Some(CachedSvg {
                color,
                parsed: shared.parse(source, color),
            });
        }
        slot.as_ref()?.parsed.as_ref().ok().cloned()
    }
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
        let cache = self.cache.0.borrow();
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
            let cache = self.cache.0.borrow();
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
            self.cache
                .resolve(&mut cx.tree.svg_cache, &self.source, color)
                .map_or([0.; 2], |img| img.size())
        };
        if self.width_full && constraints.max.width.is_finite() {
            width = constraints.max.width;
        }
        constraints.constrain(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let color = self.color_key(cx.theme());
        let tint = self.icon.then(|| resolve_color(cx.theme(), self.color));
        let current = self
            .cache
            .resolve(&mut cx.tree.svg_cache, &self.source, color);
        let mut rotation = self.placement.rotation_ticks;
        let mut spinning = false;
        if let Some(spin) = &self.spin
            && current.is_some()
            && !cx.display_preferences().reduce_motion
        {
            spinning = true;
            let elapsed = cx.now().saturating_sub(spin.start).as_nanos();
            let period = spin.period.as_nanos();
            let ticks = ((elapsed % period) * 5760 + period / 2) / period;
            rotation = (rotation + ticks as u16) % 5760;
            cx.repaint_next_frame();
        }
        self.motion.paint(
            cx,
            scene,
            current.as_ref(),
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
                if tint.is_some() || self.placement.grayscale || rotation != 0 || spinning {
                    let source = if spinning {
                        PictureSource::SpinningSvg(document, rotation)
                    } else if rotation == 0 {
                        PictureSource::Svg(document)
                    } else {
                        PictureSource::RotatedSvg(document, rotation)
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
    spin_period: Duration,
    icon: bool,
}

impl<'t> Svg<'t> {
    picture_identity_methods!();

    plico::builder_setters! {
        size(width: f32, height: f32) => size = Some([width, height]);
        /// Use this font size when an icon has no explicit dimensions.
        font_size(size: f32) => font_size = (size.is_finite() && size > 0.).then_some(size);
        width_full() => width_full = true;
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

    plico::builder_setters! {
        /// Turn clockwise once per period, starting at the angle set by `rotate`.
        /// Samples the frame clock during paint without rebuilding the view.
        /// A zero period or reduced motion leaves the artwork at its base angle.
        spin(period: Duration) => spin_period = period;
        color(color: Color) => color = Some(color);
        /// Crossfade replacements. Icons also scale about their center.
        content_transition() => animate = true;
    }

    fn spin_motion(&self) -> Option<Box<Spin>> {
        (!self.spin_period.is_zero()).then(|| {
            Box::new(Spin {
                start: self.now,
                period: self.spin_period,
            })
        })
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
    crate::widget::keyed_spec!(SvgWidget => ());

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SvgWidget {
                spin: self.spin_motion(),
                uses_current_color: self.source.contains("currentColor"),
                source: Arc::from(self.source),
                size: self.size,
                width_full: self.width_full,
                placement: self.placement,
                radius: self.radius,
                color: self.color.unwrap_or(Color::Foreground),
                cache: RetainedSvg::default(),
                motion: PictureMotion::default(),
                label: self.label,
                icon: self.icon,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget
            .spin
            .as_ref()
            .map_or(Duration::ZERO, |spin| spin.period)
            != self.spin_period
        {
            widget.spin = self.spin_motion();
            dirty |= DirtyFlags::PAINT;
        }
        if widget.source.as_ref() != self.source.as_ref() {
            widget.uses_current_color = self.source.contains("currentColor");
            widget.source = Arc::from(self.source);
            let old = widget
                .cache
                .0
                .get_mut()
                .take()
                .and_then(|cached| cached.parsed.ok());
            widget.motion.replace(old, self.animate.then_some(self.now));
            dirty |= DirtyFlags::PAINT;
            if self.size.is_none() {
                dirty |= DirtyFlags::LAYOUT;
            }
        }
        if crate::widget::update_fields!(widget, self, size, width_full) {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        let color = self.color.unwrap_or(Color::Foreground);
        if widget.color != color || widget.icon != self.icon {
            widget.color = color;
            widget.icon = self.icon;
            dirty |= DirtyFlags::PAINT;
        }
        if crate::widget::update_fields!(widget, self, placement, radius) {
            dirty |= DirtyFlags::PAINT;
        }
        dirty |= update_picture_label(&mut widget.label, self.label);
        (dirty, ())
    }
}

/// Declare an embedded SVG asset.
#[inline]
pub fn svg(asset: &SvgAsset) -> Svg<'static> {
    svg_source(asset.source())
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
        spin_period: Duration::ZERO,
        icon: false,
    }
}
