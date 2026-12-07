use std::cell::RefCell;

use kurbo::Affine;
use plico::Color;
use plico_renderer::{SemanticNode, SemanticRole, image::RasterImage, svg::SvgImage};
use plico_tree::{
    AccessCx, BoxConstraints, BoxStyle, DirtyFlags, FlexDirection, LayoutCx, PaintCx, Scene, Size,
    Ui, Widget, WidgetSpec,
};

use crate::{Options, SymbolOptions, native_symbol};

struct Symbol<'a> {
    name: &'a str,
    side: f32,
    appearance: Appearance,
}

#[derive(Default, PartialEq)]
struct Appearance {
    color: Option<Color>,
    drawing: Options,
    fill: bool,
    fallback: Option<&'static str>,
}

struct SymbolWidget {
    name: String,
    side: f32,
    appearance: Appearance,
    parsed: RefCell<Option<(u32, Option<SvgImage>)>>,
}

impl Widget for SymbolWidget {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle {
            width: plico_tree::px(self.side),
            height: plico_tree::px(self.side),
            shrink: 0.,
            ..BoxStyle::default()
        }
        .to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::new(self.side, self.side))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let bounds = cx.rect();
        let side = bounds.width().min(bounds.height());
        if side <= 0. {
            return;
        }
        let origin = bounds.center().to_vec2() - kurbo::Vec2::new(side / 2., side / 2.);
        let transform = Affine::translate(origin);
        let color = self.appearance.color.unwrap_or(Color::Foreground);
        let theme = cx.theme();
        if let Some(bitmap) = native_symbol(
            &self.name,
            side as f32,
            cx.device_scale(),
            theme.resolve_rgba(color).to_be_bytes(),
            self.appearance.fill,
            self.appearance.drawing,
        ) {
            let image = RasterImage::from_bitmap(&bitmap);
            scene.draw_image(
                image.brush().into(),
                transform * Affine::scale(side / f64::from(bitmap.dimensions()[0])),
            );
        } else if let Some(source) = self.appearance.fallback {
            let rgb = theme.resolve(color);
            let mut parsed = self.parsed.borrow_mut();
            if parsed.as_ref().is_none_or(|(previous, _)| *previous != rgb) {
                *parsed = Some((rgb, SvgImage::parse_with_current_color(source, rgb).ok()));
            }
            if let Some((_, Some(image))) = parsed.as_ref() {
                let [width, height] = image.size().map(f64::from);
                let scale = side / width.max(height);
                let offset = ((side - width * scale) / 2., (side - height * scale) / 2.);
                scene.draw_svg(
                    image.document().clone(),
                    transform * Affine::translate(offset) * Affine::scale(scale),
                );
            }
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Image;
        node.label = Some(self.name.clone());
    }

    plico_tree::impl_widget_any!();
}

impl WidgetSpec for Symbol<'_> {
    type Widget = SymbolWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, ()) {
        let mut widget = SymbolWidget {
            name: String::new(),
            side: 0.,
            appearance: Appearance::default(),
            parsed: RefCell::default(),
        };
        self.update(&mut widget);
        (widget, ())
    }

    fn update(self, widget: &mut SymbolWidget) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if widget.name != self.name {
            self.name.clone_into(&mut widget.name);
            dirty |= DirtyFlags::ACCESS | DirtyFlags::PAINT;
        }
        if widget.side != self.side {
            widget.side = self.side;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.appearance.fallback != self.appearance.fallback {
            *widget.parsed.get_mut() = None;
        }
        if widget.appearance != self.appearance {
            widget.appearance = self.appearance;
            dirty |= DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

/// Declare a named square image at the current display's scale.
/// An unavailable symbol draws the optional SVG or leaves the named box empty.
#[track_caller]
pub fn symbol(ui: &mut Ui<'_>, name: &str, options: SymbolOptions<'_>) {
    let font_size = ui.theme().metrics.font_size;
    let side = options
        .size
        .filter(|size| size.is_finite())
        .unwrap_or(if font_size == 0 {
            13.
        } else {
            f32::from(font_size)
        })
        .max(0.);
    ui.widget(Symbol {
        name,
        side,
        appearance: Appearance {
            color: options.color,
            drawing: options.drawing,
            fill: options.fill,
            fallback: options.fallback.map(|asset| asset.source()),
        },
    });
}
