// Two glass spheres, with projected annuli split at their planes for occlusion.
fn grain(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 4375.853);
}

fn rotate2(p: vec2f, angle: f32) -> vec2f {
    let c = cos(angle);
    let s = sin(angle);
    return vec2f(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn spectrum(h: f32) -> vec3f {
    return 0.53 + 0.47 * cos(6.2831853 * (h + vec3f(0., 0.67, 0.34)));
}

fn environment(p: vec2f) -> vec3f {
    let violet = exp(-3.5 * dot(p - vec2f(0.55, -0.45), p - vec2f(0.55, -0.45)));
    let amber = exp(-4. * dot(p - vec2f(-0.58, 0.57), p - vec2f(-0.58, 0.57)));
    let streak = exp(-5. * abs(p.x * 0.32 + p.y + 0.1));
    return vec3f(0.018, 0.026, 0.062) + violet * vec3f(0.038, 0.13, 0.46) + amber * vec3f(0.23, 0.13, 0.075)
        + streak * vec3f(0.065, 0.061, 0.13);
}

fn bokeh(p: vec2f, scale: f32) -> vec3f {
    let grid = p * scale;
    let id = floor(grid);
    let seed = grain(id);
    let center = vec2f(grain(id + 8.3), grain(id - 5.2)) * 0.46 + 0.27;
    let radius = 0.035 + 0.17 * seed;
    let d = length(fract(grid) - center);
    let outline = exp(-pow((d - radius) * 18., 2.));
    let haze = 1. - smoothstep(radius * 0.45, radius + 0.09, d);
    return mix(vec3f(0.27, 0.5, 0.98), vec3f(0.95, 0.65, 0.33), seed) * (outline * 0.12 + haze * 0.10)
        * smoothstep(0.45, 0.94, seed);
}

fn glass(under: vec3f, p: vec2f, center: vec2f, radius: f32, warm: f32, time: f32, pixel: f32) -> vec3f {
    let q = (p - center) / radius;
    let r = length(q);
    if r > 1. + pixel / radius {
        return under;
    }
    let z = sqrt(max(1. - dot(q, q), 0.00001));
    let n = normalize(vec3f(q, z));
    let camera = vec3f(0., 0., -1.);
    let internal = refract(camera, n, 1. / 1.49);
    let exit = n - 2. * dot(n, internal) * internal;
    let through = refract(internal, -exit, 1.49);
    let scene_uv = center + through.xy * 0.62;
    let shift = q * (0.018 + 0.013 * (1. - z));
    let refracted = vec3f(environment(scene_uv + shift).r, environment(scene_uv).g, environment(scene_uv - shift).b);
    let normal_xy = rotate2(n.xy, time * 0.27);
    let hue = dot(normal_xy, vec2f(0.57, -0.38)) + 0.56 + warm * 0.19;
    let vein = pow(
            0.5
            + 0.5 * sin(12. * normal_xy.x + 8. * normal_xy.y + 5. * n.z + sin(normal_xy.y * 12. + time * 0.6) * 1.5),
            3.,
        );
    let opal = spectrum(hue) * (0.14 + 0.4 * vein);
    let inclusion = exp(-20. * dot(normal_xy - vec2f(0.24, -0.23), normal_xy - vec2f(0.24, -0.23)));
    let inclusions = mix(vec3f(0.05, 1.03, 0.42), vec3f(1.12, 0.36, 0.06), warm) * inclusion;
    let grit = grain(floor(normal_xy * 112.) + floor(z * 73.));
    let dust = 0.13 * grit + 0.2 * pow(grit, 15.);
    let reflect_ray = reflect(camera, n);
    let mirror = environment(reflect_ray.xy) * 1.35;
    let fresnel = 0.04 + 0.96 * pow(1. - z, 5.);
    let highlight = pow(max(dot(n, normalize(vec3f(-0.53, -0.48, 0.70))), 0.), 67.);
    let edge = exp(-pow((r - 0.98) * 28., 2.)) * (0.56 - q.y * 0.18);
    let color =
        mix(refracted * 1.55 + opal + inclusions + vec3f(dust), mirror, fresnel * 0.9) + vec3f(0.52, 0.79, 1.0) * edge
        + vec3f(1.0, 0.95, 0.85) * highlight * 1.5;
    let coverage = 1. - smoothstep(1. - pixel / radius, 1. + pixel / radius, r);
    return mix(under, color, coverage);
}

fn planet(
    under: vec3f,
    p: vec2f,
    center: vec2f,
    radius: f32,
    ellipse: vec2f,
    tilt: f32,
    warm: f32,
    time: f32,
    pixel: f32,
) -> vec3f {
    let q = rotate2(p - center, -tilt);
    let disc = q / ellipse;
    let r = length(disc);
    let band = mix(0.135, 0.20, warm);
    let angle = atan2(disc.y, disc.x);
    let edge = abs(r - 1.) / band;
    let profile = exp(-edge * edge * 2.1);
    let corona = exp(-edge * edge * 0.44) * 0.26;
    let striation = 0.56 + 0.44 * pow(0.5 + 0.5 * sin(r * 93. + sin(angle * 3. - time * 0.55) * 1.2), 2.);
    let glitter = pow(grain(floor(vec2f(angle * 190., r * 450.))), 8.);
    let blue = mix(vec3f(0.10, 0.32, 1.2), vec3f(0.28, 1.04, 1.17), mix(0.68, striation, 0.62));
    let gold = mix(vec3f(0.86, 0.38, 0.17), vec3f(1.3, 1.09, 0.67), striation);
    let iridescence = spectrum(r * 1.5 + angle * 0.12 + time * 0.018);
    let ring = mix(blue, gold, warm) * (striation + glitter * mix(0.3, 1.75, warm));
    let light = (ring + iridescence * (0.18 + warm * 0.16)) * (profile + corona) * (0.81 + 0.19 * sin(angle - 0.5));
    var color = under + light * select(0., 0.84, q.y < 0.);
    color = glass(color, p, center, radius, warm, time, pixel);
    return color + light * select(0.86, 0., q.y < 0.);
}

fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let resolution = plico.resolution_time_scale.xy;
    let aspect = resolution.x / max(resolution.y, 1.);
    let time = plico.resolution_time_scale.z;
    let p = (uv - 0.5) * vec2f(aspect, 1.);
    let unit = min(aspect / 1.15, 1.);
    let pixel = 0.75 / max(resolution.y, 1.);
    let motion = sin(time * 0.47);
    var color = environment(p * vec2f(1.1, 1.7));
    color += bokeh(p + vec2f(0.12, -0.13), 9.);
    color += bokeh(p + vec2f(-0.35, 0.24), 23.) * 0.56;
    color *= 1. - 0.5 * smoothstep(0.2, 1.25, length(p));
    color = planet(
            color,
            p,
            vec2f(-0.34 * unit, 0.19),
            0.132 * unit,
            vec2f(0.456, 0.16) * unit,
            0.66 + 0.037 * motion,
            1.,
            time,
            pixel,
        );
    color = planet(
            color,
            p,
            vec2f(0.37 * unit, -0.145),
            0.104 * unit,
            vec2f(0.364, 0.118) * unit,
            0.76 - 0.04 * motion,
            0.,
            time + 9.,
            pixel,
        );
    color = 1. - exp(-color * 1.7);
    return vec4f(color, 1.);
}
