use super::{Affine, PaintFlags, PlacedNode, Rect, Scene, corner_shape, snap_box};

// MyGO ui/paint.go fitIn/placeIn and ui/svg.go drawSVG, revision 74c3f26d.
pub(super) fn draw_picture(
    scene: &mut Scene,
    node: &PlacedNode,
    transform: Affine,
    device_scale: f64,
) {
    let current = Artwork {
        svg: node.paint.svg.as_deref(),
        image: node.paint.image.as_deref(),
        color: node.paint.text_color,
    };
    if let Some(blend) = node.paint.picture_blend() {
        let k = blend.progress;
        let [x, y] = node.content_origin.map(f64::from);
        let [w, h] = node.content_size.map(f64::from);
        let bounds = Rect::new(x, y, x + w, y + h);
        for (art, opacity, scale) in [
            (
                Artwork {
                    svg: blend.previous_svg.as_deref(),
                    image: blend.previous_image.as_deref(),
                    color: blend.previous_color,
                },
                1. - k,
                1. - 0.5 * k,
            ),
            (current, k, 0.5 + 0.5 * k),
        ] {
            if opacity <= 0. {
                continue;
            }
            let mut placed = transform;
            if blend.scale_icons
                && node
                    .paint
                    .svg
                    .as_ref()
                    .is_some_and(|svg| svg.placement.icon_mask)
            {
                let center = bounds.center().to_vec2();
                placed *= Affine::translate(center)
                    * Affine::scale(f64::from(scale))
                    * Affine::translate(-center);
            }
            if opacity < 1. {
                scene.push_layer(
                    peniko::BlendMode::default(),
                    opacity,
                    transform,
                    &bounds,
                    None,
                );
            }
            draw_artwork(scene, node, placed, device_scale, art);
            if opacity < 1. {
                scene.pop_layer();
            }
        }
    } else {
        draw_artwork(scene, node, transform, device_scale, current);
    }
}

struct Artwork<'a> {
    svg: Option<&'a crate::svg::SvgImage>,
    image: Option<&'a crate::image::RasterImage>,
    color: peniko::Color,
}

fn draw_artwork(
    scene: &mut Scene,
    node: &PlacedNode,
    transform: Affine,
    device_scale: f64,
    art: Artwork<'_>,
) {
    let (size, mut placement) = if let Some(svg) = art.svg {
        (svg.size(), svg.placement)
    } else if let Some(image) = art.image {
        (image.size(), image.placement)
    } else {
        return;
    };
    let [w, h] = size.map(f64::from);
    let [x, y] = node.content_origin.map(f64::from);
    let [width, height] = node.content_size.map(f64::from);
    let bounds = Rect::new(x, y, x + width, y + height);
    if node.paint.flags.contains(PaintFlags::IMAGE_COVER) {
        placement.fit = plico::ImageFit::Cover;
    }
    let Some(destination) = placement.destination(bounds, size) else {
        return;
    };
    let destination = snap_box(destination, device_scale);
    let bounds = snap_box(bounds, device_scale);
    let visible = destination.intersect(bounds);
    if visible.width() <= 0. || visible.height() <= 0. {
        return;
    }
    let radii = node.paint.border_radii;
    let clip = visible != destination || radii.max() > 0.;
    if clip {
        scene.push_clip_layer(
            transform,
            &corner_shape(visible, radii, node.paint.corner_smoothing),
        );
    }
    let placed = transform
        * Affine::translate((destination.x0, destination.y0))
        * Affine::scale_non_uniform(destination.width() / w, destination.height() / h);
    if let Some(svg) = art.svg {
        if placement.grayscale || placement.icon_mask || placement.rotation_ticks != 0 {
            let document = svg.document().clone();
            let source = if placement.rotation_ticks == 0 {
                crate::PictureSource::Svg(document)
            } else {
                crate::PictureSource::RotatedSvg(document, placement.rotation_ticks)
            };
            scene.draw_filtered_picture(
                source,
                placed,
                placement.icon_mask.then_some(art.color),
                placement.grayscale,
            );
        } else {
            scene.draw_svg(svg.document().clone(), placed);
        }
    } else if let Some(image) = art.image {
        if placement.grayscale {
            scene.draw_grayscale_picture(
                crate::PictureSource::Bitmap(image.brush().clone()),
                placed,
            );
        } else {
            scene.draw_image(image.brush().into(), placed);
        }
    }
    if clip {
        scene.pop_layer();
    }
}
