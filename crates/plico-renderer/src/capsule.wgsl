// Integrate the circular edge across four equal strips of a pixel. Sweep
// along the shallower axis so each strip sees a slope <= 1 at the centre.
// A negative coordinate lies on the straight segment adjoining the cap.
fn plico_cap_coverage(q: vec2f, radius: f32, d: f32) -> f32 {
    // Only pixels within a half diagonal can straddle the curved edge.
    if radius < 2. || abs(d) >= 0.708 || min(q.x, q.y) <= -0.5 {
        return clamp(0.5 - d, 0., 1.);
    }
    let x = max(vec4f(min(q.x, q.y)) + vec4f(-0.375, -0.125, 0.125, 0.375), vec4f(0.));
    let heights = sqrt(max(vec4f(radius * radius) - x * x, vec4f(0.)));
    let strips = clamp(heights + vec4f(0.5 - max(q.x, q.y)), vec4f(0.), vec4f(1.));
    return dot(strips, vec4f(0.25));
}

// Local coordinates from top left, in physical pixels. A square is a circle.
fn plico_capsule_coverage(p: vec2f, size: vec2f) -> f32 {
    let half_size = size * 0.5;
    let r = min(half_size.x, half_size.y);
    if r <= 0. {
        return 0.;
    }
    let q = abs(p - half_size) - half_size + r;
    return plico_cap_coverage(q, r, length(max(q, vec2f(0.))) - r);
}
