//! Asset identifiers are scoped to the enclosing host. A script cannot open a
//! file, request a URL or compile arbitrary WGSL by supplying a string.
use crate::{content::UiImageFit, tyle_widget};
use plico::{
    Bitmap, ImageAsset, ShaderAsset, SvgAsset,
    widgets::{NetImageOptions, NetImageSource},
};
use plico_tree::{
    prelude::{Color, Ui},
    widgets,
};
use std::{collections::HashMap, rc::Rc, time::Duration};

/// Supply with `ui.provide(Rc::clone(&assets), ...)`. The host owns downloads
/// and cache invalidation. Only resource names cross the VM boundary.
#[derive(Default)]
pub struct UiAssets {
    pub images: HashMap<String, ImageAsset>,
    pub arrivals: HashMap<String, Duration>,
    pub bitmaps: HashMap<String, Bitmap>,
    pub vectors: HashMap<String, SvgAsset>,
    pub shaders: HashMap<String, ShaderAsset>,
}

fn assets(ui: &Ui<'_>) -> Option<Rc<UiAssets>> {
    ui.env::<Rc<UiAssets>>().cloned()
}

fn placeholder(ui: &mut Ui<'_>, width: f32, height: f32) {
    widgets::box_()
        .size(width.max(0.), height.max(0.))
        .background(Color::Control)
        .show(ui);
}

#[derive(tyle::Tyle)]
struct PictureStyle {
    width: f32,
    height: f32,
    radius: f32,
    fit: UiImageFit,
    x: f32,
    y: f32,
    grayscale: bool,
}

// Keep placement consistent across retained bitmaps, decoded images and SVG.
macro_rules! place {
    ($view:expr, $style:ident, $label:ident) => {
        $view
            .size($style.width, $style.height)
            .radius($style.radius)
            .fit($style.fit.native())
            .object_position($style.x, $style.y)
            .grayscale($style.grayscale)
            .aria_label($label)
    };
}

#[tyle_widget]
fn image(ui: &mut Ui, asset: &str, label: &str, style: &PictureStyle, transition: bool) {
    let resources = assets(ui);
    if let Some(data) = resources.as_ref().and_then(|r| r.images.get(asset)) {
        let view = place!(widgets::image(data), style, label);
        if transition {
            view.content_transition()
        } else {
            view
        }
        .show(ui);
    } else {
        placeholder(ui, style.width, style.height);
    }
}

#[tyle_widget]
fn bitmap(ui: &mut Ui, asset: &str, label: &str, style: &PictureStyle) {
    let resources = assets(ui);
    if let Some(data) = resources.as_ref().and_then(|r| r.bitmaps.get(asset)) {
        place!(widgets::bitmap(data), style, label).show(ui);
    } else {
        placeholder(ui, style.width, style.height);
    }
}

#[derive(tyle::Tyle)]
struct DownloadStyle {
    width: f32,
    height: f32,
    radius: f32,
    fit: UiImageFit,
    placeholder: u32,
    max_side: u32,
    no_fade: bool,
}

#[tyle_widget]
fn net_image(ui: &mut Ui, asset: &str, label: &str, style: &DownloadStyle) {
    let resources = assets(ui);
    let source = resources.as_ref().and_then(|r| {
        Some(NetImageSource {
            asset: r.images.get(asset)?,
            arrived_at: r.arrivals.get(asset).copied(),
        })
    });
    let options = NetImageOptions {
        fit: style.fit.native(),
        placeholder: Color::Rgba(style.placeholder),
        max_side: style.max_side,
        no_fade: style.no_fade,
    };
    widgets::net_image(source, options)
        .size(style.width, style.height)
        .radius(style.radius)
        .aria_label(label)
        .show(ui);
}

#[tyle_widget(factory = with_icon)]
fn icon(ui: &mut Ui, asset: &str, size: f32, rgba: u32) {
    if let Some(data) = assets(ui).and_then(|r| r.vectors.get(asset).copied()) {
        widgets::icon(&data)
            .size(size, size)
            .color(Color::Rgba(rgba))
            .show(ui);
    } else {
        placeholder(ui, size, size);
    }
}

#[derive(tyle::Tyle)]
struct VectorEffect {
    rotation: f32,
    spin_ms: u32,
    tint: Option<u32>,
    transition: bool,
}

#[tyle_widget]
fn svg(ui: &mut Ui, asset: &str, label: &str, style: &PictureStyle, effect: &VectorEffect) {
    if let Some(data) = assets(ui).and_then(|r| r.vectors.get(asset).copied()) {
        let source = match effect.tint {
            Some(tint) => widgets::icon(&data).color(Color::Rgba(tint)),
            None => widgets::svg(&data),
        };
        let mut view = place!(source, style, label)
            .rotate(effect.rotation)
            .spin(Duration::from_millis(effect.spin_ms.into()));
        if effect.transition {
            view = view.content_transition();
        }
        view.show(ui);
    } else {
        placeholder(ui, style.width, style.height);
    }
}

macro_rules! asset_factory {
    ($factory:ident, $widget:ident, $($ty:ty),+) => {
        pub fn $factory(mut self) -> Result<Self, crate::ScriptError> {
            $(self.expose_type::<$ty>();)+
            $widget::register(&mut self)?;
            Ok(self)
        }
    };
}

#[tyle_widget(factory = with_shader)]
fn shader(
    ui: &mut Ui,
    asset: &str,
    width: f32,
    height: f32,
    values: &[f32],
    animated: bool,
    pointer: bool,
) {
    if let Some(data) = assets(ui).and_then(|r| r.shaders.get(asset).copied()) {
        let effect = widgets::shader(&data)
            .size(width, height)
            .values(values)
            .animated(animated);
        let effect = if pointer {
            effect.pointer_uniforms()
        } else {
            effect
        };
        if let Err(error) = effect.show(ui) {
            widgets::text(error).show(ui);
        }
    } else {
        placeholder(ui, width, height);
    }
}

#[tyle_widget(factory = with_backdrop_blur)]
fn backdrop_blur(ui: &mut Ui, width: f32, height: f32, radius: f32, tint: u32, opacity: f32) {
    let blur = plico::BackdropBlur {
        radius,
        tint: Color::Rgba(tint),
        tint_opacity: opacity,
    }
    .validated();
    if let Err(error) = widgets::backdrop_blur(blur).size(width, height).show(ui) {
        widgets::text(error).show(ui);
    }
}

#[derive(tyle::Tyle)]
enum UiEdge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(tyle::Tyle)]
struct ScrollEdgeOptions {
    side: UiEdge,
    width: f32,
    height: f32,
    radius: f32,
    tint: u32,
    opacity: f32,
}

#[derive(tyle::Tyle)]
enum ShaderOption {
    Time(f32),
    Animated(bool),
    Paused(bool),
    Pointer,
    Outset { x: f32, y: f32 },
    Transition { index: u16, milliseconds: u16 },
    Param { name: String, values: Vec<f32> },
}

#[tyle_widget]
fn shader_with(
    ui: &mut Ui,
    asset: &str,
    width: f32,
    height: f32,
    values: &[f32],
    options: &[ShaderOption],
) {
    use plico::ShaderValue;
    let Some(data) = assets(ui).and_then(|r| r.shaders.get(asset).copied()) else {
        return placeholder(ui, width, height);
    };
    let mut effect = widgets::shader(&data).size(width, height).values(values);
    for option in options {
        effect = match option {
            ShaderOption::Time(seconds) => effect.time(*seconds),
            ShaderOption::Animated(active) => effect.animated(*active),
            ShaderOption::Paused(paused) => effect.paused(*paused),
            ShaderOption::Pointer => effect.pointer_uniforms(),
            ShaderOption::Outset { x, y } => effect.paint_outset(*x, *y),
            ShaderOption::Transition {
                index,
                milliseconds,
            } => effect.transition_value(*index as usize, *milliseconds),
            ShaderOption::Param { name, values } => {
                let value = match *values.as_slice() {
                    [x] => ShaderValue::Float(x),
                    [x, y] => ShaderValue::Vec2([x, y]),
                    [x, y, z] => ShaderValue::Vec3([x, y, z]),
                    [x, y, z, w] => ShaderValue::Vec4([x, y, z, w]),
                    _ => {
                        return widgets::text("Shader parameters require 1 to 4 components")
                            .show(ui);
                    }
                };
                effect.param(name, value)
            }
        };
    }
    if let Err(error) = effect.show(ui) {
        widgets::text(error).show(ui);
    }
}

impl crate::NativeComponents {
    asset_factory!(with_image, image, UiImageFit, PictureStyle);
    asset_factory!(with_bitmap, bitmap, UiImageFit, PictureStyle);
    asset_factory!(with_svg, svg, UiImageFit, PictureStyle, VectorEffect);
    asset_factory!(with_net_image, net_image, UiImageFit, DownloadStyle);
    asset_factory!(with_shader_options, shader_with, ShaderOption);

    pub fn with_scroll_edge(mut self) -> Result<Self, crate::ScriptError> {
        use plico::ScrollEdgeSide;
        self.expose_type::<UiEdge>();
        self.register("scroll_edge", |ui, props: &ScrollEdgeOptions| {
            let side = match props.side {
                UiEdge::Top => ScrollEdgeSide::Top,
                UiEdge::Bottom => ScrollEdgeSide::Bottom,
                UiEdge::Left => ScrollEdgeSide::Left,
                UiEdge::Right => ScrollEdgeSide::Right,
            };
            let options = plico::BackdropBlur {
                radius: props.radius,
                tint: Color::Rgba(props.tint),
                tint_opacity: props.opacity,
            }
            .validated();
            if let Err(error) = widgets::scroll_edge(side, options)
                .size(props.width, props.height)
                .show(ui)
            {
                widgets::text(error).show(ui);
            }
            None
        })?;
        Ok(self)
    }
}
