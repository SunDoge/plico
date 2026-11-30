use super::{Affine, PaintFlags, PaintScene, PlacedNode, Rect, Scene, corner_shape, snap_box};

// MyGO ui/paint.go fitIn/placeIn and ui/svg.go drawSVG, revision 74c3f26d.
pub(super) fn draw_picture(
    scene: &mut Scene,
    node: &PlacedNode,
    transform: Affine,
    device_scale: f64,
) {
    let (size, placement) = if let Some(svg) = &node.paint.svg {
        (svg.size(), svg.placement)
    } else if let Some(image) = &node.paint.image {
        (image.size(), image.placement)
    } else {
        return;
    };
    let [w, h] = size.map(f64::from);
    let [x, y] = node.content_origin.map(f64::from);
    let [width, height] = node.content_size.map(f64::from);
    if w <= 0. || h <= 0. || width <= 0. || height <= 0. {
        return;
    }
    let fit = if node.paint.flags.contains(PaintFlags::IMAGE_COVER) {
        plico::ImageFit::Cover
    } else {
        placement.fit
    };
    let sx = width / w;
    let sy = height / h;
    let [sx, sy] = match fit {
        plico::ImageFit::FillBox => [sx, sy],
        plico::ImageFit::Contain => [sx.min(sy); 2],
        plico::ImageFit::Cover => [sx.max(sy); 2],
        plico::ImageFit::ScaleDown => [sx.min(sy).min(1.); 2],
        plico::ImageFit::NaturalSize => [1.; 2],
    };
    let (dw, dh) = (w * sx, h * sy);
    let [px, py] = placement.position.map(f64::from);
    let left = x + (width - dw) * px;
    let top = y + (height - dh) * py;
    let destination = snap_box(Rect::new(left, top, left + dw, top + dh), device_scale);
    let bounds = snap_box(Rect::new(x, y, x + width, y + height), device_scale);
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
    if let Some(svg) = &node.paint.svg {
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
                placement.icon_mask.then_some(node.paint.text_color),
                placement.grayscale,
            );
        } else {
            scene.draw_svg(svg.document().clone(), placed);
        }
    } else if let Some(image) = &node.paint.image {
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
