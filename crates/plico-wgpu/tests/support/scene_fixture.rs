use plico_renderer::{Scene, ShaderEffect, ShaderEffectId, ShaderEffectSource};

pub use crate::render_fixture::{backdrop_copy, fixed_liquid_glass};

pub const BACKDROP_BLUR: &str = "fn plico_effect(uv:vec2f)->vec4f { return plico_backdrop_blur(uv,plico.values[0].x*plico.resolution_time_scale.w); }";

pub fn shader_scene(
    id: ShaderEffectId,
    source: ShaderEffectSource,
    size: [f32; 2],
    scale: f64,
    time: f32,
    values: &[f32],
) -> Scene {
    ShaderEffect::new(id, source, size, scale, time, values.into()).into()
}
