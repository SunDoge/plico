use kurbo::{Affine, Rect};
use peniko::{BrushRef, Fill};
use plico_renderer::{
    Scene, ShaderEffectId, ShaderEffectSource, TextContext, widget::PaintContext,
};

pub fn fill_rect<'a>(
    scene: &mut Scene,
    brush: impl Into<BrushRef<'a>>,
    [x0, y0, x1, y1]: [f64; 4],
) {
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        brush,
        None,
        &Rect::new(x0, y0, x1, y1),
    );
}

#[allow(dead_code, reason = "test binaries use only the fixtures they need")]
pub fn clip_rect(scene: &mut Scene, [x0, y0, x1, y1]: [f64; 4]) {
    scene.push_clip_layer(Affine::IDENTITY, &Rect::new(x0, y0, x1, y1));
}

pub fn backdrop_copy() -> ShaderEffectSource {
    ShaderEffectSource::with_backdrop(
        "fn plico_effect(uv: vec2f) -> vec4f { return plico_backdrop_at(uv); }",
        true,
    )
    .unwrap()
}

pub const BACKDROP_BLUR: &str = "fn plico_effect(uv:vec2f)->vec4f { return plico_backdrop_blur(uv,plico.values[0].x*plico.resolution_time_scale.w); }";

pub fn fixed_liquid_glass() -> ShaderEffectSource {
    ShaderEffectSource::with_backdrop(plico_renderer::shader::LIQUID_GLASS_WGSL, true)
        .unwrap()
        .with_backdrop_prefilter(Some(10.))
        .unwrap()
        .with_builtin(Some(plico::ShaderBuiltin::LiquidGlass))
        .unwrap()
}

pub fn shader_scene(
    text: &mut TextContext,
    id: ShaderEffectId,
    source: ShaderEffectSource,
    [width, height]: [f32; 2],
    scale: f64,
    time: f32,
    values: &[f32],
) -> Scene {
    let mut paint = PaintContext::new(width, height, scale, text);
    paint.draw_shader_effect(id, source, time, values.into());
    paint.finish()
}
