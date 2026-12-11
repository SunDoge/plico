fn plico_effect(uv: vec2f) -> vec4f {
    let progress = plico.values[0].x;
    let saturation = plico.values[0].y;
    let matte = vec3f(plico.values[0].zw, plico.values[1].x);
    let extent = mix(vec2f(0.22, 0.24), vec2f(1.0), progress);
    let bend = smoothstep(0.0, 0.35, progress) * (1.0 - smoothstep(0.55, 1.0, progress));
    var local = (uv - 0.5) / extent;
    let lower = clamp(local.y + 0.5, 0.0, 1.0);
    local.x /= 1.0 - 0.23 * bend * lower * lower;
    local.y *= 1.0 + 0.19 * bend * pow(clamp(abs(2.0 * local.x), 0.0, 1.0), 2.0);
    let edge = 0.5 - max(abs(local.x), abs(local.y));
    let feather = max(fwidth(edge) * 0.5, 0.0001);
    let coverage = select(smoothstep(-feather, feather, edge), 1.0, progress >= 1.0);
    let photo = plico_backdrop_at(clamp(local + 0.5, vec2f(0.0), vec2f(1.0)));
    let luma = dot(photo.rgb, vec3f(0.2126, 0.7152, 0.0722));
    return vec4f(mix(matte, mix(vec3f(luma), photo.rgb, saturation), coverage), 1.0);
}
