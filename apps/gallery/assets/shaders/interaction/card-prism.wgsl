fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let variant = u32(plico.values[0].x);
    let light = 0.74 * uv.x + 0.56 * uv.y + 0.13 * sin(uv.y * 4.6 - uv.x * 2.1);
    let spectrum = 0.5 + 0.5 * cos(6.283 * (light + vec3<f32>(0.01, 0.22, 0.43)));
    let reflection = pow(max(0.0, 1.0 - abs(uv.x - 0.36 + uv.y * 0.46) * 1.55), 2.5);
    let falloff = 0.10 * distance(uv, vec2<f32>(0.43, 0.39));
    if variant == 0u {
        let metal = mix(vec3<f32>(0.43, 0.38, 0.47), vec3<f32>(0.58, 0.52, 0.62), reflection);
        return vec4<f32>(mix(metal, spectrum, 0.22 + 0.13 * reflection) - falloff, 1.0);
    }
    let silver = vec3<f32>(0.93, 0.94, 0.95) - falloff;
    let strength = select(0.13, 0.29, variant == 1u);
    return vec4<f32>(mix(silver, spectrum, strength * (0.23 + 0.77 * reflection)), 1.0);
}
