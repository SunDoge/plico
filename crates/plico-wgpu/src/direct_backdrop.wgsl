struct PlicoDirectCompositeState {
    region: vec4f,
    clip: vec4f,
    mask: vec4f,
    flags: vec4f,
    blend: vec4f,
}
@group(2) @binding(0)
var<uniform> plico_direct_composite: PlicoDirectCompositeState;
@group(3) @binding(0)
var plico_direct_clip_mask: texture_2d<f32>;
@group(3) @binding(1)
var plico_direct_clip_sampler: sampler;

@fragment
fn fs_direct_composite(input: PlicoVertexOutput) -> @location(0) vec4f {
    let position = input.position.xy;
    let state = plico_direct_composite;
    let world = position + state.flags.xy;
    var coverage = 1.;
    if state.flags.w > 0.5 {
        if state.flags.w > 1.5 {
            coverage = plico_shape_coverage(world - state.clip.xy, state.clip.zw, state.mask);
        } else {
            coverage = plico_shape_coverage(world - state.clip.xy, state.clip.zw, vec4f(0.));
        }
    } else if any(world < state.clip.xy) || any(world >= state.clip.xy + state.clip.zw) {
        discard;
    }
    if state.flags.z != 0. {
        if any(world < state.mask.xy) || any(world >= state.mask.xy + state.mask.zw) {
            discard;
        }
        coverage *= plico_sample_clip_mask(
                plico_direct_clip_mask,
                plico_direct_clip_sampler,
                world - state.mask.xy,
                state.mask.zw,
                state.flags.z,
            );
    }
    if coverage <= 0. {
        discard;
    }
    let uv = (position - state.region.xy) / state.region.zw;
    let pixel = plico_effect(uv);
    let previous = backdrop_original_mapped_at_lod(uv, 0.);
    return mix(previous, pixel, coverage * state.blend.x);
}
