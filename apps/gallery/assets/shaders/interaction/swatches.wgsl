// Original material studies used as entries in the moodboard.
fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let kind = plico.values[0].x;
    let grain = fract(sin(dot(uv * 1000.0, vec2<f32>(17.81, 52.83))) * 49123.2) - 0.5;
    var color = vec3<f32>(0.86, 0.83, 0.76);
    if kind < 1.0 {
        let fiber = sin(uv.x * 145.0 + 1.7 * sin(uv.y * 6.0));
        let fold = 0.7 + 0.3 * sin(uv.x * 23.0 + 1.8 * uv.y);
        color *= 0.71 + 0.29 * fold + 0.028 * fiber;
    } else if kind < 3.0 {
        let panel = smoothstep(0.03, 0.12, uv.x) * (1.0 - smoothstep(0.84, 0.96, uv.x));
        let gap = smoothstep(0.02, 0.065, abs(uv.x - 0.48 + uv.y * 0.12));
        color = vec3<f32>(0.43, 0.21, 0.09) + vec3<f32>(0.53, 0.35, 0.16) * panel * gap;
    } else if kind < 4.0 {
        let water = sin(20.0 * uv.x + 11.0 * uv.y + sin(23.0 * uv.y) * 2.8);
        let ripple = abs(water * sin(31.0 * uv.y - 20.0 * uv.x + cos(17.0 * uv.x) * 2.2));
        color = vec3<f32>(0.31, 0.66, 0.65) + 0.26 * (1.0 - smoothstep(0.007, 0.065, ripple));
    } else if kind < 5.0 {
        let vein = abs(sin(5.0 * uv.x - 8.0 * uv.y + 1.3 * sin(4.0 * (uv.x + uv.y))));
        color = vec3<f32>(0.85, 0.84, 0.81) - vec3<f32>(0.18, 0.13, 0.08) * (1.0 - smoothstep(0.002, 0.04, vein));
    } else if kind < 7.0 {
        let p = uv - vec2<f32>(0.22, 0.89);
        let branch = abs(p.x + 0.3 * p.y + 0.22 * sin(23.0 * p.y));
        let leaf = 1.0 - smoothstep(0.02, 0.15, branch);
        color = mix(vec3<f32>(0.91, 0.90, 0.79), vec3<f32>(0.54, 0.59, 0.39), 0.72 * leaf);
    } else {
        let band = abs(length((uv - vec2<f32>(0.57, 1.02)) * vec2<f32>(1.0, 1.23)) - 0.73);
        let iridescence = 0.5 + 0.5 * cos(45.0 * band + vec3<f32>(1.0, 3.0, 5.0));
        color = mix(vec3<f32>(0.93, 0.92, 0.90), iridescence, 0.50 * (1.0 - smoothstep(0.00, 0.06, band)));
    }
    return vec4<f32>(clamp(color + grain * 0.042, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
