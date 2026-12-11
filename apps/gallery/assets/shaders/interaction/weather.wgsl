// A time-driven sky with independent high cloud and low mist layers.
fn hash(cell: vec2<f32>) -> f32 {
    let q = fract(cell * vec2<f32>(0.1031, 0.1099));
    let r = q + dot(q, q.yx + vec2<f32>(32.17));
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let local = fract(p);
    let blend = local * local * (3.0 - 2.0 * local);
    let a = hash(cell);
    let b = hash(cell + vec2<f32>(1.0, 0.0));
    let c = hash(cell + vec2<f32>(0.0, 1.0));
    let d = hash(cell + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, blend.x), mix(c, d, blend.x), blend.y);
}

fn cloud_noise(q: vec2<f32>) -> f32 {
    let r = vec2<f32>(q.x + q.y * 0.28, q.y - q.x * 0.32);
    return 0.51 * noise(q) + 0.29 * noise(r * 2.1 + vec2<f32>(4.4, 0.8)) + 0.14 * noise(q * 4.65 + vec2<f32>(0.2, 5.7))
        + 0.06 * noise(r * 9.3 + vec2<f32>(6.2, 2.3));
}

fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let hour = plico.values[0].x;
    let dawn = smoothstep(4.8, 6.1, hour) * (1.0 - smoothstep(6.4, 7.6, hour));
    let dusk = smoothstep(17.0, 18.2, hour) * (1.0 - smoothstep(18.6, 19.8, hour));
    let twilight = max(dawn, dusk);
    let day = smoothstep(5.8, 7.5, hour) * (1.0 - smoothstep(17.2, 19.0, hour));
    let light = max(day, twilight);

    let horizon = pow(uv.y, 0.73);
    let night_zenith = vec3<f32>(0.031, 0.051, 0.12);
    let night_horizon = vec3<f32>(0.17, 0.20, 0.32);
    let day_zenith = vec3<f32>(0.24, 0.40, 0.65);
    let day_horizon = vec3<f32>(0.56, 0.69, 0.82);
    let dusk_zenith = vec3<f32>(0.30, 0.34, 0.49);
    let dusk_horizon = vec3<f32>(0.80, 0.66, 0.57);
    let night_sky = mix(night_zenith, night_horizon, horizon);
    let day_sky = mix(day_zenith, day_horizon, horizon);
    let warm_sky = mix(dusk_zenith, dusk_horizon, horizon);
    var sky = mix(mix(night_sky, day_sky, day), warm_sky, twilight);

    let q = uv * vec2<f32>(2.85, 6.3) + vec2<f32>(0.076 * hour - uv.y * 0.55, 1.3);
    let density = cloud_noise(q + vec2<f32>(0.0, noise(uv * 2.7) * 0.63));
    let wisps = noise(uv * vec2<f32>(5.0, 17.0) + vec2<f32>(-hour * 0.13, 4.7));
    let cloud = smoothstep(0.38, 0.79, density + 0.12 * horizon + 0.07 * wisps);
    let mist = smoothstep(0.22, 0.73, uv.y)
        * smoothstep(0.34, 0.66, noise(uv * vec2<f32>(1.7, 6.3) + vec2<f32>(hour * 0.17, 2.1)));

    let stellar_grid = uv * vec2<f32>(92.0, 137.0);
    let star_cell = floor(stellar_grid);
    let star_rng = hash(star_cell);
    let star_position = vec2<f32>(hash(star_cell + vec2<f32>(7.2, 10.9)), hash(star_cell + vec2<f32>(2.6, 20.5)));
    let star =
        (1.0
            - smoothstep(0.027, 0.16, length(fract(stellar_grid) - mix(vec2<f32>(0.2), vec2<f32>(0.8), star_position))))
        * smoothstep(0.88, 0.997, star_rng);
    sky += vec3<f32>(0.72, 0.80, 1.0) * star * (1.0 - light) * (1.0 - 0.68 * cloud);

    let moon_uv = select(vec2<f32>(0.075, 0.74), vec2<f32>(0.91, 0.52), hour < 12.0);
    let lunar = (uv - moon_uv) * vec2<f32>(1.0, 1.42);
    let moon = 1.0 - smoothstep(0.032, 0.037, length(lunar));
    let cut = smoothstep(0.028, 0.036, length(lunar - vec2<f32>(-0.020, 0.005)));
    sky += (1.0 - light) * vec3<f32>(0.63, 0.66, 0.79) * moon * cut * (1.0 - 0.55 * cloud);

    let solar = clamp((hour - 9.0) / 7.2, 0.0, 1.0);
    let sun_uv = vec2<f32>(0.60 + solar * 0.48, 0.38 - sin(3.14159 * solar) * 0.21);
    let sun = length((uv - sun_uv) * vec2<f32>(1.0, 1.42));
    let disc = 1.0 - smoothstep(0.024, 0.031, sun);
    let halo = exp(-sun * 22.0);
    sky += day * vec3<f32>(0.95, 0.81, 0.62) * (0.66 * disc + 0.43 * halo) * (1.0 - cloud * 0.47);

    let night_cloud = vec3<f32>(0.20, 0.23, 0.35);
    let day_cloud = vec3<f32>(0.91, 0.95, 1.0);
    let warm_cloud = vec3<f32>(0.90, 0.74, 0.65);
    let cloud_color = mix(mix(night_cloud, day_cloud, day), warm_cloud, twilight);
    sky = mix(sky, cloud_color, cloud * (0.38 + 0.42 * light));
    sky = mix(sky, cloud_color, mist * (0.10 + 0.32 * light));
    let wind = clamp((hour - 16.25) / 4.2, 0.0, 1.0);
    let leaf_pos = vec2f(0.39 + wind * 0.31, 0.06 + wind * 0.44);
    let leaf = uv - leaf_pos;
    let tilt = vec2f(0.61, 0.79);
    let leaf_uv = vec2f(dot(leaf, tilt), dot(leaf, vec2f(-tilt.y, tilt.x)));
    let leaf_shape = 1.0 - smoothstep(0.8, 1.0, length(leaf_uv / vec2f(0.017, 0.0048)));
    let leaf_fade = smoothstep(0.0, 0.17, wind) * (1.0 - smoothstep(0.86, 1.0, wind));
    sky = mix(sky, vec3f(0.93, 0.64, 0.22), leaf_shape * leaf_fade);
    return vec4<f32>(clamp(sky, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
