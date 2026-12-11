fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let sweep = 1.30 * plico.values[0].x - 0.18;
    let light = exp(-64.0 * pow(uv.x - 0.11 * uv.y - sweep, 2.0));
    let shade = vec3<f32>(plico.values[0].y) + 0.28 * light;
    return vec4<f32>(shade, 1.0);
}
