// Per-corner radius: top-left, top-right, bottom-right, bottom-left, selected
// by the point's quadrant. The CPU shrinks overlapping adjacent corners first.
fn plico_clip_corner_radius(p: vec2f, size: vec2f, radii: vec4f) -> f32 {
    let top = select(radii.x, radii.y, p.x >= size.x * 0.5);
    let bottom = select(radii.w, radii.z, p.x >= size.x * 0.5);
    return select(bottom, top, p.y < size.y * 0.5);
}
fn plico_clip_round_rect_distance(p: vec2f, size: vec2f, radii: vec4f) -> f32 {
    // Most controls share one radius; skip the per-corner quadrant selects
    // and only evaluate them for explicitly asymmetric boxes.
    var radius = radii.x;
    if any(radii != vec4f(radii.x)) {
        radius = plico_clip_corner_radius(p, size, radii);
    }
    let r = clamp(radius, 0., min(size.x, size.y) * 0.5);
    let q = abs(p - size * 0.5) - size * 0.5 + r;
    return length(max(q, vec2f(0))) + min(max(q.x, q.y), 0.) - r;
}
fn plico_shape_coverage(p: vec2f, size: vec2f, radii: vec4f) -> f32 {
    if all(radii <= vec4f(0.)) {
        // Exact pixel-area coverage for an axis-aligned rectangle, including corners.
        let c = clamp(min(size, p + 0.5) - max(vec2f(0), p - 0.5), vec2f(0), vec2f(1));
        return c.x * c.y;
    }
    return clamp(0.5 - plico_clip_round_rect_distance(p, size, radii), 0., 1.);
}
