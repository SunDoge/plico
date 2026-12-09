//! Paint the picker with shared gradients and clip primitives on all hosts.

use kurbo::{Affine, Circle, Rect, Stroke};
use peniko::{Color as BrushColor, Fill, Gradient};
use plico_renderer::{ShadowProfile, corner_shape::corner_shape, style::CornerRadii};

use crate::{Color, PaintCx, Scene, style::resolve_color};

const WHITE: BrushColor = BrushColor::WHITE;
const BLACK: BrushColor = BrushColor::BLACK;

pub(super) fn saturation(
    cx: &PaintCx<'_>,
    scene: &mut Scene,
    rgba: u32,
    saturation: f64,
    brightness: f64,
) {
    let bounds = cx.rect();
    let metrics = cx.theme().metrics;
    let [r, g, b, _] = rgba.to_be_bytes();
    let hue = BrushColor::from_rgb8(r, g, b);
    let radius = f32::from(metrics.radius);
    let shape = corner_shape(bounds, CornerRadii::uniform(radius), 1.);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        &Gradient::new_linear((bounds.x0, bounds.y0), (bounds.x1, bounds.y0))
            .with_stops([WHITE, hue]),
        None,
        &shape,
    );
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        &Gradient::new_linear((bounds.x0, bounds.y0), (bounds.x0, bounds.y1))
            .with_stops([BLACK.multiply_alpha(0.), BLACK]),
        None,
        &shape,
    );

    let center = (
        bounds.x0 + saturation * bounds.width(),
        bounds.y1 - brightness * bounds.height(),
    );
    let thumb = Circle::new(center, f64::from(metrics.spacing) * 1.75);
    scene.stroke(
        &Stroke::new(4.),
        Affine::IDENTITY,
        BLACK.multiply_alpha(0.3),
        None,
        &thumb,
    );
    scene.stroke(&Stroke::new(2.), Affine::IDENTITY, WHITE, None, &thumb);
    if cx.focus_visible() {
        scene.stroke(
            &Stroke::new(1.5),
            Affine::IDENTITY,
            resolve_color(cx.theme(), Color::Focus),
            None,
            &shape,
        );
    }
}

fn checkers(scene: &mut Scene, rect: Rect, step: f64) {
    scene.fill(Fill::NonZero, Affine::IDENTITY, WHITE, None, &rect);
    let gray = BrushColor::from_rgb8(204, 204, 204);
    let cols = (rect.width() / step).ceil() as usize;
    let rows = (rect.height() / step).ceil() as usize;
    for y in 0..rows {
        for x in (y % 2..cols).step_by(2) {
            let left = rect.x0 + x as f64 * step;
            let top = rect.y0 + y as f64 * step;
            let tile = Rect::new(
                left,
                top,
                (left + step).min(rect.x1),
                (top + step).min(rect.y1),
            );
            scene.fill(Fill::NonZero, Affine::IDENTITY, gray, None, &tile);
        }
    }
}

pub(super) fn swatch(cx: &PaintCx<'_>, scene: &mut Scene, rgba: u32, radius: f32, cell: f64) {
    let rect = cx.rect();
    let shape = corner_shape(rect, CornerRadii::uniform(radius), 1.);
    let [r, g, b, alpha] = rgba.to_be_bytes();
    if alpha != 255 {
        scene.push_clip_layer(Affine::IDENTITY, &shape);
        checkers(scene, rect, cell);
        scene.pop_layer();
    }
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        BrushColor::from_rgba8(r, g, b, alpha),
        None,
        &shape,
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Channel {
    Hue,
    Opacity(u32),
}

pub(super) fn channel(
    cx: &PaintCx<'_>,
    scene: &mut Scene,
    channel: Channel,
    fraction: f64,
    grow: f32,
) {
    const HUES: [BrushColor; 7] = [
        BrushColor::from_rgb8(255, 0, 0),
        BrushColor::from_rgb8(255, 255, 0),
        BrushColor::from_rgb8(0, 255, 0),
        BrushColor::from_rgb8(0, 255, 255),
        BrushColor::from_rgb8(0, 0, 255),
        BrushColor::from_rgb8(255, 0, 255),
        BrushColor::from_rgb8(255, 0, 0),
    ];
    let spacing = f64::from(cx.theme().metrics.spacing);
    let bounds = cx.rect();
    let bar = bounds.inset((0., -spacing * 0.5));
    let shape = corner_shape(bar, CornerRadii::uniform(bar.height() as f32 * 0.5), 0.);
    let gradient = Gradient::new_linear((bar.x0, bar.y0), (bar.x1, bar.y0));
    let gradient = match channel {
        Channel::Hue => gradient.with_stops(HUES),
        Channel::Opacity(rgba) => {
            scene.push_clip_layer(Affine::IDENTITY, &shape);
            checkers(scene, bar, spacing * 1.5);
            scene.pop_layer();
            let [r, g, b, _] = rgba.to_be_bytes();
            let color = BrushColor::from_rgb8(r, g, b);
            gradient.with_stops([color.multiply_alpha(0.), color])
        }
    };
    scene.fill(Fill::NonZero, Affine::IDENTITY, &gradient, None, &shape);

    let knob = (spacing * 3.).min(bounds.width());
    let center = (
        bounds.x0 + knob * 0.5 + (bounds.width() - knob) * fraction,
        bounds.center().y,
    );
    let scale = f64::from(grow);
    let thumb = Rect::from_center_size(center, (knob * scale, bounds.height() * scale));
    let radius = thumb.width() * 0.5;
    scene.draw_box_shadow_profile(
        Affine::translate((0., 1.)),
        thumb,
        BLACK.multiply_alpha(0.3),
        ShadowProfile {
            radius,
            std_dev: 1.5,
            corner_smoothing: 0.,
        },
    );
    let shape = corner_shape(thumb, CornerRadii::uniform(radius as f32), 0.);
    scene.fill(Fill::NonZero, Affine::IDENTITY, WHITE, None, &shape);
    if cx.focus_visible() {
        scene.stroke(
            &Stroke::new(1.5),
            Affine::IDENTITY,
            resolve_color(cx.theme(), Color::Focus),
            None,
            &shape,
        );
    }
}
