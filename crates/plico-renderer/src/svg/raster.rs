//! Rasterize SVG filter chains that only need coverage before tinting.
//! Adapted from resvg 0.48.1 (68b14c4c, MIT). See licenses/resvg-MIT.txt.

mod blur;
mod effect;
mod graph;
mod shadow;

use resvg::{
    tiny_skia::{
        FillRule, IntRect, Mask, MaskType, Paint, PathBuilder, Pixmap, PixmapMut, PixmapPaint,
        Transform,
    },
    usvg::{self, Group, Node},
};

use effect::Effect;

pub(crate) fn supports(tree: &usvg::Tree) -> bool {
    let filters = tree.filters();
    if filters.is_empty() || !filters.iter().all(|f| Effect::from_filter(f).is_some()) {
        return false;
    }
    // render_node rejects zero-area paths. We draw solid lines ourselves,
    // but a gradient or pattern on such a line needs stock whole-tree replay.
    let solid = tree.linear_gradients().is_empty()
        && tree.radial_gradients().is_empty()
        && tree.patterns().is_empty();
    solid
        || (supported_strokes(tree.root())
            && tree.masks().iter().all(|m| supported_strokes(m.root())))
}

fn supported_strokes(group: &Group) -> bool {
    group.children().iter().all(|node| match node {
        Node::Group(g) => supported_strokes(g),
        Node::Path(p) if node.abs_layer_bounding_box().is_none() => p
            .stroke()
            .is_none_or(|s| matches!(s.paint(), usvg::Paint::Color(_))),
        _ => true,
    })
}

pub(crate) fn render(tree: &usvg::Tree, transform: Transform, target: &mut PixmapMut<'_>) {
    // Match resvg's max_filter_bbox for the entire document, including
    // nested masks. Never allocate a layer based on unchecked SVG bounds.
    let w = target.width();
    let h = target.height();
    let Some(limit) = IntRect::from_xywh(
        (w as i32).saturating_mul(-2),
        (h as i32).saturating_mul(-2),
        w.saturating_mul(5),
        h.saturating_mul(5),
    ) else {
        return resvg::render(tree, transform, target);
    };
    draw(tree.root(), transform, target, limit);
}

fn draw(group: &Group, ts: Transform, target: &mut PixmapMut<'_>, limit: IntRect) {
    for node in group.children() {
        if let Node::Group(g) = node {
            if g.opacity().get() == 0. {
                continue;
            }
            let local = ts.pre_concat(g.transform());
            if !g.should_isolate() {
                draw(g, local, target, limit);
                continue;
            }
            if composite(g, local, target, limit).is_some() {
                continue;
            }
        }
        // render_node rejects zero-area boxes (horizontal and vertical
        // rules). Keep solid strokes in their original coordinates as well
        // to avoid rounding away fractional coverage at a curve's edge.
        if let Node::Path(path) = node
            && path.is_visible()
            && (path.fill().is_none() || node.abs_layer_bounding_box().is_none())
            && let Some(stroke) = path.stroke()
            && let usvg::Paint::Color(c) = stroke.paint()
        {
            let mut paint = Paint {
                anti_alias: path.rendering_mode().use_shape_antialiasing(),
                ..Default::default()
            };
            paint.set_color_rgba8(c.red, c.green, c.blue, stroke.opacity().to_u8());
            target.stroke_path(path.data(), &paint, &stroke.to_tiny_skia(), ts, None);
        } else if let Some(b) = node.abs_layer_bounding_box() {
            // Cancel render_node's automatic alignment of the bounding box to (0,0).
            resvg::render_node(node, ts.pre_translate(b.x(), b.y()), target);
        }
    }
}

// Return None before touching the destination to delegate an unsupported
// group (e.g. an unfamiliar filter, clip, or blend mode) to stock resvg.
fn composite(g: &Group, ts: Transform, target: &mut PixmapMut<'_>, limit: IntRect) -> Option<()> {
    if g.blend_mode() != usvg::BlendMode::Normal {
        return None;
    }
    let effect = match g.filters() {
        [] => None,
        [filter] if g.mask().is_none() && g.clip_path().is_none() => {
            Some(Effect::from_filter(filter)?.scaled(ts)?)
        }
        _ => return None,
    };

    // Preserve resvg's exact integer layer origin until the paths are
    // rasterized. Cropping earlier changes tiny-skia's edge coverage.
    let bounds = g.layer_bounding_box().transform(ts)?;
    let pad = if effect.is_some() { 0 } else { 2 };
    let rect = IntRect::from_xywh(
        (bounds.left().floor() as i32).checked_sub(pad)?,
        (bounds.top().floor() as i32).checked_sub(pad)?,
        (bounds.width().ceil() as u32).checked_add(2 * pad as u32)?,
        (bounds.height().ceil() as u32).checked_add(2 * pad as u32)?,
    )?;
    let Some(rect) = rect.intersect(&limit) else {
        return Some(());
    };
    let (mut x, mut y) = (rect.x(), rect.y());
    let (w, h) = (rect.width(), rect.height());
    // Leave illustration-sized allocations to the renderer's general limits.
    if w.max(h) > 1024 {
        return None;
    }
    let local = ts.post_translate(-(x as f32), -(y as f32));
    let mut layer = Pixmap::new(w, h)?;
    draw(g, local, &mut layer.as_mut(), limit);
    if let Some(effect) = effect {
        let Some(ink) = coverage_bounds(&layer) else {
            // All recognized effects preserve a transparent input.
            return Some(());
        };
        let crop = effect.region(ink.to_rect(), w, h)?;
        if crop.width() != w || crop.height() != h {
            layer = layer.clone_rect(crop)?;
            x = x.checked_add(crop.x())?;
            y = y.checked_add(crop.y())?;
        }
        effect.apply(&mut layer)?;
    }
    // Keep simple cutouts local even when their child artwork is filtered.
    if let Some(clip) = g.clip_path() {
        let [Node::Path(path)] = clip.root().children() else {
            return None;
        };
        if clip.clip_path().is_some() || !path.is_visible() {
            return None;
        }
        let rule = match path.fill()?.rule() {
            usvg::FillRule::NonZero => FillRule::Winding,
            usvg::FillRule::EvenOdd => FillRule::EvenOdd,
        };
        let mut mask = Mask::new(w, h)?;
        mask.fill_path(
            path.data(),
            rule,
            path.rendering_mode().use_shape_antialiasing(),
            local.pre_concat(clip.transform()),
        );
        layer.apply_mask(&mask);
    }
    if let Some(mask) = g.mask() {
        apply_mask(mask, local, &mut layer, limit)?;
    }
    let paint = PixmapPaint {
        opacity: g.opacity().get(),
        ..Default::default()
    };
    target.draw_pixmap(x, y, layer.as_ref(), &paint, Transform::identity(), None);
    Some(())
}

// Stroke bounds can miss nested shadows, while child filter regions often
// span the whole viewport. Measure the coverage once before the blur passes.
fn coverage_bounds(layer: &Pixmap) -> Option<IntRect> {
    let w = layer.width() as usize;
    let (mut x0, mut y0, mut x1, mut y1) = (w, layer.height() as usize, 0, 0);
    for (y, row) in layer.pixels().chunks_exact(w).enumerate() {
        if let Some(left) = row.iter().position(|p| p.alpha() != 0) {
            x0 = x0.min(left);
            y0 = y0.min(y);
            x1 = x1.max(row.iter().rposition(|p| p.alpha() != 0).unwrap() + 1);
            y1 = y + 1;
        }
    }
    IntRect::from_ltrb(x0 as i32, y0 as i32, x1 as i32, y1 as i32)
}

// Apply a group mask after compositing the children's effects.
fn apply_mask(mask: &usvg::Mask, ts: Transform, layer: &mut Pixmap, limit: IntRect) -> Option<()> {
    if mask.mask().is_some() {
        return None;
    }
    let (w, h) = (layer.width(), layer.height());
    let mut pixels = Pixmap::new(w, h)?;
    draw(mask.root(), ts, &mut pixels.as_mut(), limit);
    let region = mask.rect().transform(ts)?;
    if ts.has_skew()
        || region.left() > 0.
        || region.top() > 0.
        || region.right() < w as f32
        || region.bottom() < h as f32
    {
        let mut clip = Mask::new(w, h)?;
        let path = PathBuilder::from_rect(mask.rect().to_rect());
        clip.fill_path(&path, FillRule::Winding, true, ts);
        pixels.apply_mask(&clip);
    }
    let kind = match mask.kind() {
        usvg::MaskType::Luminance => MaskType::Luminance,
        usvg::MaskType::Alpha => MaskType::Alpha,
    };
    layer.apply_mask(&Mask::from_pixmap(pixels.as_ref(), kind));
    Some(())
}

#[cfg(test)]
mod tests;
