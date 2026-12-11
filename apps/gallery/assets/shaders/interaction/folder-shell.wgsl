fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let tint = plico.values[0].xyz;
    let diffuse = exp(-8.0 * distance(uv, vec2<f32>(0.33, 0.18)));
    let sheen = 0.56 * (1.0 - uv.y) + 0.34 * diffuse;
    let surface = mix(tint, vec3<f32>(1.0, 0.99, 0.96), sheen);
    return vec4<f32>(surface, 0.63 + 0.34 * uv.y);
}
