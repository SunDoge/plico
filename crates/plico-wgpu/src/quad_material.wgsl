@fragment
fn fs_main(input: Vertex) -> @location(0) vec4f {
    let clip_alpha = fragment_clip(input.position, input.clip, input.clip_params, input.mask_rect);
    if input.config.z == OUTER_SHADOW {
        let alpha = input.color.a * outer_shadow_coverage(
                fragment_world(input.position) - input.third_color.xy,
                input.config,
                input.gradient,
                input.border,
            ) * clip_alpha;
        return vec4f(input.color.rgb * alpha, alpha);
    }
    if input.config.z == 8. {
        let half_width = input.config.y;
        let covered = circular_arc_coverage(
                input.local - input.border.xy,
                input.border.z,
                half_width,
                input.gradient,
                input.config.w,
            );
        let alpha = input.color.a * covered * clip_alpha;
        return vec4f(input.color.rgb * alpha, alpha);
    }
    if input.config.z == 7. {
        let covered = elliptical_ring_coverage(input.local - input.size * 0.5, input.gradient, input.config.y);
        let alpha = input.color.a * covered * clip_alpha;
        return vec4f(input.color.rgb * alpha, alpha);
    }
    if input.config.z >= 6. {
        return inset_shadow_pixel(input.local, input.gradient, input.config, input.color, clip_alpha);
    }
    if input.config.z >= 5. {
        if input.config.y > 0. && input.gradient.y == 0. {
            let size = input.gradient.zw;
            let radius = clamp(input.config.x, 0., min(size.x, size.y) * 0.5);
            return contour_pixel(
                    input.local,
                    size,
                    radius,
                    input.config.w,
                    input.config.y,
                    input.color,
                    input.border,
                    input.clip_params.y < 0.,
                    clip_alpha,
                );
        }
        let alpha = input.color.a * shadow_coverage(
                input.local - vec2f(input.gradient.x),
                input.gradient.zw,
                input.config.x,
                input.gradient.y,
                input.config.w,
            ) * clip_alpha;
        return vec4f(input.color.rgb * alpha, alpha);
    }
    if input.config.z >= 4. {
        if input.config.x < 0. {
            let mask = sample_image(input.uv, input.local, vec2f(0.), input.border, -1., 0., 1.).r;
            let pixel = path_gradient_color(
                    array(input.color, input.color2, input.third_color, input.radii),
                    input.local,
                    input.gradient,
                    vec4f(input.config.y, input.gradient.w, input.clip_params.yw),
                    input.config.x,
                    mask,
                );
            return pixel * coverage(input.local, input.size, vec4f(0.)) * clip_alpha;
        }
        let sampled = sample_image(
                input.uv,
                input.local,
                input.gradient.xy,
                input.border,
                input.clip_params.w,
                input.config.x,
                input.color2.x,
            );
        let pixel = image_color(sampled, input.color2, input.color);
        return pixel * coverage(input.local, input.size, input.radii) * clip_alpha;
    }
    if input.config.z >= 2. {
        let glyph = textureSampleLevel(glyph_atlas, glyph_sampler, input.uv, 0.);
        if input.config.z >= 3. {
            return glyph * input.color.a * clip_alpha;
        }
        return vec4f(input.color.rgb * glyph.a * input.color.a, glyph.a * input.color.a) * clip_alpha;
    }
    var fill: vec4f;
    if input.config.z > 0.5 {
        let uv = input.local / input.size;
        fill = plico_material(
                Material(uv, input.size, input.color, input.color2, frame.size_time_scale.z, input.config.w),
            );
    } else {
        fill = quad_gradient(input.local, input.size, input.color, input.color2, input.gradient, input.clip_params.y);
    }
    return quad_pixel(
            input.local,
            input.size,
            input.radii,
            fill,
            input.border,
            input.config.y,
            input.clip_params.y,
            clip_alpha,
        );
}
