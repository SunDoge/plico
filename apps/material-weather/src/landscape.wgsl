// Layered paper-cut ridges in normalized card coordinates.
fn ridge(x: f32, phase: f32) -> f32 {
    return 0.061 * sin(7. * x + phase) + 0.029 * cos(15. * x + phase) + 0.012 * sin(33. * x);
}
fn plico_effect(uv: vec2f) -> vec4f {
    let night = plico.values[0].x;
    let size = plico.resolution_time_scale.xy;
    let edge = 1. / size.y;
    let aspect = size.x / size.y;
    let delta = (uv - vec2f(0.77, 0.41)) * vec2f(aspect, 1.);
    let d = length(delta);
    var sky = mix(vec3f(0.77, 0.76, 1.), vec3f(1., 0.77, 0.64), uv.y);
    sky = mix(sky, mix(vec3f(0.13, 0.12, 0.34), vec3f(0.64, 0.44, 0.7), uv.y), night);
    sky += vec3f(0.13, 0.09, 0.01) * exp(-4. * d);
    let sun = 1. - smoothstep(0.207 - edge, 0.207 + edge, d);
    let phase = smoothstep(0.18 - edge, 0.18 + edge, length(delta - vec2f(0.09, -0.065)));
    sky = mix(sky, vec3f(1., 0.95, 0.77), sun * mix(1., phase, night));
    for(var i = 0; i < 4; i++) {
        let t = f32(i);
        let y = 0.59 + 0.119 * t + ridge(uv.x, 1.7 * t + 1.);
        let tone = mix(vec3f(0.66, 0.53, 0.79), vec3f(0.17, 0.14, 0.37), t / 3.);
        sky = mix(sky, tone * (1. - 0.45 * night), smoothstep(y - edge, y + edge, uv.y));
    }
    return vec4f(sky, 1.);
}
