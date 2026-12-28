// Continuous-corner field and Illinois inverse adapted from MyGO
// internal/gpu/metal/shader.metal at ee3d4bd9 (MIT), Copyright 2026 MyGo
// contributors. See ../third_party/mygo-LICENSE.
fn plico_corner_curve(len: f32, rho: f32) -> f32 {
    let polynomial = (((-0.926054 * rho + 3.15601) * rho - 3.64122) * rho + 1.26803) * rho + 0.268531;
    return len + 1. - 1. / (1. - rho * rho * min(len, 1.) * polynomial);
}

// u is the signed inset from the nearest pair of edges. The caller
// chooses the circular fallback and supplies a strictly positive radius.
fn plico_continuous_corner(u: vec2f, size: vec2f, radius: f32) -> f32 {
    let edge = -min(u.x, u.y);
    let extent = 1.528665 * radius;
    var continuous = edge;
    if u.x < extent && u.y < extent {
        let a = max(vec2<f32>(1.0) - u / extent, vec2<f32>(0.0));
        let len = length(a);
        let high = max(a.x, a.y);
        var rho = 0.0;
        if high > 0.0 {
            rho = min(min(a.x, a.y) / high, 1.0);
        }
        let curve = plico_corner_curve(len, rho);
        let q = max(a * 1.528665 - vec2<f32>(0.528665), vec2<f32>(0.0));
        let circle = length(q) * 0.654166 + 0.345834;
        let clamp_xy = clamp((vec2<f32>(1.528665) - size / (2.0 * radius)) / 0.528665, vec2<f32>(0.0), vec2<f32>(1.0));
        let effective = mix(extent, radius, max(clamp_xy.x, clamp_xy.y));
        var direction = -1.0;
        if a.y > a.x {
            direction = 1.0;
        }
        let weight = clamp(0.5 - direction + direction * rho, 0.0, 1.0);
        let fx = mix(curve, circle, clamp_xy.x);
        let fy = mix(curve, circle, clamp_xy.y);
        continuous = max(edge, min(max(effective - u.x, effective - u.y), 0.0) + extent * (mix(fx, fy, weight) - 1.0));
    }
    return continuous;
}
