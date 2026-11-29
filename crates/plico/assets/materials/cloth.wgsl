fn displacement(uv: vec2f) -> vec3f {
    let grid = clamp(uv, vec2f(0.), vec2f(1.)) * 6.;
    let cell = min(vec2u(grid), vec2u(5u));
    let local = grid - vec2f(cell);
    let i = 3u + cell.y * 7u + cell.x;
    return mix(
            mix(plico.values[i].xyz, plico.values[i + 1u].xyz, local.x),
            mix(plico.values[i + 7u].xyz, plico.values[i + 8u].xyz, local.x),
            local.y,
        );
}

fn plico_effect(uv: vec2f) -> vec4f {
    let scale = max(plico.resolution_time_scale.w, 0.01);
    let stage = plico.resolution_time_scale.xy / scale;
    let card = plico.values[1].xy;
    let background = vec4f(plico.values[0].xyz, 1.);
    let output_point = (uv - 0.5) * stage;
    var tilt = plico.values[1].z;
    let left_clip = plico.values[2].y;
    let right_clip = plico.values[2].z;
    // Fade rotation near clipped edges where the source capture has no pixels.
    if left_clip > 0. || right_clip > 0. {
        let x = uv.x * stage.x;
        var distance = 48.;
        if left_clip > 0. {
            distance = min(distance, x - left_clip + 1.);
        }
        if right_clip > 0. {
            distance = min(distance, right_clip - 1. - x);
        }
        tilt *= smoothstep(0., 48., distance);
    }
    let stage_point = vec2f(
            cos(tilt) * output_point.x + sin(tilt) * output_point.y,
            -sin(tilt) * output_point.x + cos(tilt) * output_point.y,
        );
    let original_edge = max(abs(output_point.x) - card.x * 0.5, abs(output_point.y) - card.y * 0.5);
    let base = select(background, plico_backdrop_at(uv), original_edge > 1.);
    let folding = plico.values[1].w > 0.5;
    var rest = stage_point;
    if folding {
        for(var i = 0; i < 5; i++) {
            let d = displacement(rest / card + 0.5);
            rest = stage_point * (1. - d.z / 440.) - d.xy;
        }
    }

    let radius = plico.values[2].x;
    let q = abs(rest) - card * 0.5 + radius;
    let distance = length(max(q, vec2f(0.))) + min(max(q.x, q.y), 0.) - radius;
    let coverage = clamp(0.5 - distance * scale, 0., 1.);
    if coverage <= 0. {
        return base;
    }
    let sample_uv = clamp(rest, -card * 0.5 + 0.5, card * 0.5 - 0.5) / stage + 0.5;
    let photo = plico_backdrop_at(sample_uv).rgb;
    if !folding {
        return mix(base, vec4f(photo, 1.), coverage);
    }
    let texel = rest / card + 0.5;
    let sx = vec2f(0.018, 0.);
    let sy = vec2f(0., 0.018);
    let dx = displacement(texel + sx) - displacement(texel - sx);
    let dy = displacement(texel + sy) - displacement(texel - sy);
    let normal = normalize(cross(vec3f(card.x * 0.036, 0., 0.) + dx, vec3f(0., card.y * 0.036, 0.) + dy));
    let shade = clamp(0.3 + 0.7 * dot(normal, vec3f(0.35, -0.55, 1.)), 0.38, 1.12);
    return mix(base, vec4f(clamp(photo * shade, vec3f(0.), vec3f(1.)), 1.), coverage);
}
