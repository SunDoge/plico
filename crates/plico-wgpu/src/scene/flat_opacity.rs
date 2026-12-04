use super::{PreparedScene, device_rect};
use crate::{Draw, Quad, QuadGeometry};
use kurbo::Rect;

// Like MyGO's ui/group.go, bound the pairwise overlap proof. Pixel-aligned
// opaque fills also survive the RGBA8 intermediate exactly, which is required
// to substitute a draw into Plico's existing composition path.
const MAX_FILLS: usize = 32;

fn pixel_aligned(rect: Rect) -> bool {
    [rect.x0, rect.y0, rect.x1, rect.y1]
        .into_iter()
        .all(|edge| edge.is_finite() && edge.fract() == 0.)
}

pub(super) fn flat_opacity(
    child: &PreparedScene,
    layer_clip: Rect,
    alpha: f32,
) -> Option<(Vec<Quad>, Rect)> {
    if child.draw_count() > MAX_FILLS || !pixel_aligned(layer_clip) {
        return None;
    }
    let mut fills: Vec<Quad> = Vec::new();
    let mut ink = None;
    for draw in child.draw_iter() {
        let Draw::Quad(quad) = draw else { return None };
        let color = quad.colors[0];
        if !matches!(quad.geometry, QuadGeometry::AxisAligned)
            || quad.radii != [0.; 4]
            || quad.clip_radii != [0.; 4]
            || quad.border_width != 0.
            || quad.shadow_sigma != 0.
            || quad.shadow_hole.is_some()
            || quad.material
            || quad.colors[1] != color
            || color[3] != 1.
            || color[..3]
                .iter()
                .any(|&v| !(0. ..=1.).contains(&v) || (v * 255.).round() / 255. != v)
            || quad.validate().is_err()
        {
            return None;
        }
        let rect = device_rect(quad.rect);
        let clip = quad
            .clip
            .map_or(layer_clip, |clip| device_rect(clip).intersect(layer_clip));
        if !pixel_aligned(rect) || !pixel_aligned(clip) {
            return None;
        }
        let visible = rect.intersect(clip);
        if visible.width() <= 0. || visible.height() <= 0. {
            continue;
        }
        if fills.iter().any(|fill| {
            let intersection = visible.intersect(device_rect(fill.clip.expect("flat fill clip")));
            intersection.width() > 0. && intersection.height() > 0.
        }) {
            return None;
        }
        let color = [color[0], color[1], color[2], alpha];
        let xywh = |rect: Rect| [rect.x0, rect.y0, rect.width(), rect.height()].map(|v| v as f32);
        // Keep all surviving samples away from the quad's interpolated AA
        // edge. The integer clip is authoritative at these pixel centers.
        let mut fill = Quad::new(xywh(visible.inflate(1., 1.)), color);
        fill.clip = Some(xywh(visible));
        fills.push(fill);
        ink = Some(ink.map_or(visible, |bounds: Rect| bounds.union(visible)));
    }
    Some((fills, ink.unwrap_or(Rect::ZERO)))
}

#[cfg(test)]
mod tests {
    use crate::Renderer;
    use kurbo::{Affine, Rect};
    use peniko::{BlendMode, Color, Fill};
    use plico_renderer::{PaintScene, Scene};

    #[test]
    #[ignore = "requires a working wgpu adapter"]
    fn flat_opacity_matches_isolated_rectangles_and_keeps_overlapping_groups() {
        let mut renderer = pollster::block_on(Renderer::new()).unwrap();
        let mut isolated = pollster::block_on(Renderer::new()).unwrap();
        isolated.force_isolated_opacity = true;
        let size = [48, 32];
        for (alpha, second_x, clip_x, expected_passes) in [
            (0.25, 17., 5., 0),
            (0.63, 19., 5., 0),
            (0.75, 16., 5., 1),
            (0.77, 17., 5.25, 1),
        ] {
            let mut scene = Scene::new();
            scene.push_layer(
                BlendMode::default(),
                alpha,
                Affine::IDENTITY,
                &Rect::new(clip_x, 5., 44., 25.),
                None,
                None,
            );
            for (rect, color) in [
                (Rect::new(3., 2., 17., 20.), Color::from_rgb8(255, 0, 0)),
                (
                    Rect::new(second_x, 7., 36., 28.),
                    Color::from_rgb8(0, 0, 255),
                ),
            ] {
                scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &rect);
            }
            scene.pop_layer();
            let bg = [0.125, 0.5, 0.75, 1.];
            let actual = renderer.render_scene(&scene, size, bg, true).unwrap();
            let expected = isolated.render_scene(&scene, size, bg, false).unwrap();
            assert_eq!(actual, expected, "opacity {alpha}");
            assert_eq!(renderer.batch_stats().layer_color_passes, expected_passes);
        }
    }
}
