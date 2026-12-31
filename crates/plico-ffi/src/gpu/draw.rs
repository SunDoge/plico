use super::{Gpu, Resource, with_gpu};
use crate::{
    abi::{Rect, input},
    error::{Error, Result, argument, boundary},
};
use kurbo::{Affine, Stroke};
use peniko::{Color, ImageBrushRef};
use plico_renderer::{BoxContour, Layer, ShaderEffect, ShadowProfile};
use std::sync::Arc;

const FILL: u32 = 1;
const BORDER: u32 = 2;
const SHADOW: u32 = 3;
const TEXT: u32 = 4;
const IMAGE: u32 = 5;
const SHADER: u32 = 6;
const PATH_FILL: u32 = 7;
const PATH_STROKE: u32 = 8;
const CLIP: u32 = 9;
const OPACITY: u32 = 10;
const TRANSFORM: u32 = 11;
const POP: u32 = 12;
const TEXTURE: u32 = 13;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Draw {
    kind: u32,
    rgba: u32,
    bounds: Rect,
    radius: f32,
    value: f32,
    resource: u64,
    values: *const f32,
    count: usize,
}

fn color(rgba: u32) -> Color {
    let [r, g, b, a] = rgba.to_be_bytes();
    Color::from_rgba8(r, g, b, a)
}

enum Scope {
    Layer,
    Transform(Affine),
}

impl Gpu {
    /// Only the final swap commits a new frame. No caller-owned data escapes.
    unsafe fn record(&mut self, draws: &[Draw], scale: f32, clear: u32) -> Result<()> {
        let scene = &mut self.scratch;
        // Discard partial commands if a preceding submit unwound.
        if !scene.commands.is_empty() {
            scene.reset();
        }
        let mut scopes = Vec::new();
        let mut direct_scene = false;
        let mut transform = Affine::scale(scale.into());
        for (index, draw) in draws.iter().enumerate() {
            let invalid = |reason| Error::Invalid {
                kind: "draw",
                index,
                reason,
            };
            let rect = draw.bounds;
            if !rect.valid()
                || !draw.radius.is_finite()
                || draw.radius < 0.
                || !draw.value.is_finite()
            {
                return Err(invalid("invalid geometry or value"));
            }
            let bounds = kurbo::Rect::new(
                rect.x.into(),
                rect.y.into(),
                (rect.x + rect.width).into(),
                (rect.y + rect.height).into(),
            );
            let local = || transform * Affine::translate(bounds.origin().to_vec2());
            let contour = || BoxContour::new(bounds, draw.radius);
            let brush = color(draw.rgba);
            let resource = || self.resources.get(&draw.resource).ok_or(Error::Closed);
            match draw.kind {
                FILL => scene.draw_box_fill(transform, contour(), brush),
                BORDER if draw.value > 0. => {
                    scene.draw_inside_border(transform, contour(), draw.value, brush)
                }
                SHADOW
                    if draw.value >= 0.
                        && f64::from(draw.value) * transform.as_coeffs()[0] <= 64. =>
                {
                    scene.draw_box_shadow(
                        transform,
                        bounds,
                        brush,
                        ShadowProfile::new(draw.radius.into(), draw.value.into()),
                    );
                }
                TEXT => {
                    let Resource::Text(text) = resource()? else {
                        return Err(invalid("expected text"));
                    };
                    scene.draw_paragraph(Arc::clone(text), local());
                }
                IMAGE if rect.width > 0. && rect.height > 0. => {
                    let fit = |w: f64, h: f64| {
                        local() * Affine::scale_non_uniform(bounds.width() / w, bounds.height() / h)
                    };
                    match resource()? {
                        Resource::Image(image) => scene.draw_image(
                            ImageBrushRef::from(image),
                            fit(image.width.into(), image.height.into()),
                        ),
                        Resource::Svg(svg) => {
                            let [w, h] = svg.size();
                            scene.draw_svg(svg.document().clone(), fit(w.into(), h.into()));
                        }
                        _ => return Err(invalid("expected an image or SVG")),
                    }
                }
                TEXTURE if rect.width > 0. && rect.height > 0. => {
                    let device = self.device.as_ref().ok_or(Error::Closed)?;
                    device.draw(scene, draw.resource, local(), bounds.size())?;
                    direct_scene = true;
                }
                SHADER if rect.width > 0. && rect.height > 0. => {
                    let Resource::Shader(id, source) = resource()? else {
                        return Err(invalid("expected shader"));
                    };
                    if draw.count > 256 {
                        return Err(invalid("too many shader parameters"));
                    }
                    let values = unsafe { input(draw.values, draw.count)? };
                    if !values.iter().all(|v| v.is_finite()) {
                        return Err(invalid("non-finite shader parameter"));
                    }
                    let effect = ShaderEffect::new(
                        *id,
                        source.clone(),
                        [rect.width, rect.height],
                        transform.as_coeffs()[0],
                        draw.value,
                        values.into(),
                    );
                    scene.draw_shader_effect(effect, local());
                }
                PATH_FILL | PATH_STROKE => {
                    let Resource::Path(path) = resource()? else {
                        return Err(invalid("expected path"));
                    };
                    if draw.kind == PATH_FILL {
                        scene.fill_transformed(local(), brush, path);
                    } else if draw.value > 0. {
                        scene.stroke_transformed(
                            &Stroke::new(draw.value.into()),
                            local(),
                            brush,
                            path,
                        );
                    } else {
                        return Err(invalid("invalid stroke width"));
                    }
                }
                CLIP => {
                    scene.push_box_clip(transform, contour());
                    scopes.push(Scope::Layer);
                }
                OPACITY if (0. ..=1.).contains(&draw.value) => {
                    scene.push_layer(Layer::new(draw.value));
                    scopes.push(Scope::Layer);
                }
                TRANSFORM if draw.value > 0. => {
                    scopes.push(Scope::Transform(transform));
                    transform = local() * Affine::scale(draw.value.into());
                    if !transform.is_finite() || transform.as_coeffs()[0] <= 0. {
                        return Err(invalid("invalid transform"));
                    }
                }
                POP => match scopes.pop().ok_or_else(|| invalid("unmatched pop"))? {
                    Scope::Layer => scene.pop_layer(),
                    Scope::Transform(old) => transform = old,
                },
                _ => return Err(invalid("unsupported operation or invalid parameter")),
            }
            if scopes.len() > 64 {
                return Err(invalid("nesting exceeds 64"));
            }
        }
        if !scopes.is_empty() {
            return Err(argument("unclosed draw scope"));
        }
        self.clear = color(clear);
        self.direct_scene = direct_scene;
        std::mem::swap(&mut self.scene, &mut self.scratch);
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_gpu_submit_v1(
    gpu: u64,
    draws: *const Draw,
    count: usize,
    scale: f32,
    clear: u32,
) -> i32 {
    boundary(|| {
        if !plico_text::valid_device_scale(scale.into()) || count > 1_048_576 {
            return Err(argument("invalid device scale or draw count"));
        }
        let draws = unsafe { input(draws, count)? };
        with_gpu(gpu, |gpu| {
            let result = unsafe { gpu.record(draws, scale, clear) };
            // On success scratch holds the replaced scene. On failure it
            // holds the incomplete batch, which may also reference resources.
            gpu.scratch.reset();
            result
        })
    })
}
