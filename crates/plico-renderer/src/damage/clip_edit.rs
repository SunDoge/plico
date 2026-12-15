use crate::{PaintCommand, PictureSource, PrimitiveShape};
use kurbo::{Affine, Rect};
use peniko::Brush;

use super::{DamageRects, DamageRegion};

#[derive(Default)]
pub(super) struct ClipEdit {
    first: Option<(Rect, Rect)>,
    additional: Vec<(Rect, Rect)>,
}

impl ClipEdit {
    // Prove that edits affect only rectangular scissor clips. In
    // particular, cached path masks can depend on the
    // parent clip's extent and backdrop readers can affect other pixels.
    pub(super) fn observe(
        &mut self,
        command: &PaintCommand,
        changed_from: Option<&PaintCommand>,
    ) -> bool {
        match command {
            PaintCommand::PushClip { .. } => {
                let Some(current) = rect_clip(command) else {
                    return false;
                };
                let Some(previous) = changed_from else {
                    return true;
                };
                let Some(old) = rect_clip(previous).filter(|old| *old != current) else {
                    return false;
                };
                if self.first.is_none() {
                    self.first = Some((old, current));
                } else if self.additional.len() < 7 {
                    self.additional.push((old, current));
                } else {
                    return false;
                }
                true
            }
            PaintCommand::Fill {
                brush: Brush::Solid(_),
                ..
            }
            | PaintCommand::PopLayer
            | PaintCommand::Svg { .. }
            | PaintCommand::FilteredPicture {
                source:
                    PictureSource::Svg(_)
                    | PictureSource::RotatedSvg(..)
                    | PictureSource::SpinningSvg(..),
                ..
            } => changed_from.is_none(),
            PaintCommand::Fill {
                brush: Brush::Image(_),
                shape,
                transform,
                brush_transform,
                ..
            } => {
                changed_from.is_none()
                    && is_analytic_bitmap(shape.primitive(), *transform)
                    && brush_transform.is_none_or(|transform| positive_axes(transform).is_some())
            }
            PaintCommand::FilteredPicture {
                source: PictureSource::Bitmap(_),
                transform,
                ..
            } => changed_from.is_none() && positive_axes(*transform).is_some(),
            _ => false,
        }
    }

    pub(super) fn add_damage(self, width: u32, height: u32, regions: &mut DamageRects) {
        // All clips combine by intersection. If the final coverage changed,
        // at least one clip changed coverage at that pixel.
        for (old, new) in self.first.into_iter().chain(self.additional) {
            for strip in strips(old, new) {
                regions.add_with_merge(DamageRegion::Rect(strip).for_surface(width, height), false);
            }
        }
    }
}

fn positive_axes(transform: Affine) -> Option<(f64, f64)> {
    let [x, xy, yx, y, tx, ty] = transform.as_coeffs();
    (x > 0.
        && y > 0.
        && xy == 0.
        && yx == 0.
        && [x, y, tx, ty].iter().all(|value| value.is_finite()))
    .then_some((x, y))
}

fn is_analytic_bitmap(shape: Option<PrimitiveShape>, transform: Affine) -> bool {
    let Some((x, y)) = positive_axes(transform) else {
        return false;
    };
    match shape {
        Some(PrimitiveShape::Rect(_)) => true,
        // Match wgpu's analytical image geometry. Other cases can use
        // a raster mask, which this proof does not cover.
        Some(PrimitiveShape::RoundedRect(_)) => (x - y).abs() < 1e-9,
        _ => false,
    }
}

fn strips(old: Rect, new: Rect) -> [Rect; 4] {
    // Keep AA coverage around each moving edge. Round before cutting the
    // strips so two scissors can never cover the same physical pixel.
    let padding = 2.;
    let old_outer = old.inflate(padding, padding).expand();
    let new_outer = new.inflate(padding, padding).expand();
    if old_outer.intersect(new_outer).is_zero_area() {
        return [old_outer, new_outer, Rect::ZERO, Rect::ZERO];
    }
    let outer = old_outer.union(new_outer);
    let stable = Rect::new(
        if old.x0 == new.x0 {
            outer.x0
        } else {
            (old.x0.max(new.x0) + padding).ceil()
        },
        if old.y0 == new.y0 {
            outer.y0
        } else {
            (old.y0.max(new.y0) + padding).ceil()
        },
        if old.x1 == new.x1 {
            outer.x1
        } else {
            (old.x1.min(new.x1) - padding).floor()
        },
        if old.y1 == new.y1 {
            outer.y1
        } else {
            (old.y1.min(new.y1) - padding).floor()
        },
    );
    if stable.width() <= 0. || stable.height() <= 0. {
        return [outer, Rect::ZERO, Rect::ZERO, Rect::ZERO];
    }
    [
        Rect::new(outer.x0, outer.y0, outer.x1, stable.y0),
        Rect::new(outer.x0, stable.y1, outer.x1, outer.y1),
        Rect::new(outer.x0, stable.y0, stable.x0, stable.y1),
        Rect::new(stable.x1, stable.y0, outer.x1, stable.y1),
    ]
}

fn rect_clip(command: &PaintCommand) -> Option<Rect> {
    let PaintCommand::PushClip { transform, clip } = command else {
        return None;
    };
    let Some(PrimitiveShape::Rect(rect)) = clip.primitive() else {
        return None;
    };
    let [x, xy, yx, y, tx, ty] = transform.as_coeffs();
    if x <= 0. || x != y || xy != 0. || yx != 0. || !tx.is_finite() || !ty.is_finite() {
        return None;
    }
    let rect = transform.transform_rect_bbox(rect);
    (rect.width() > 0.
        && rect.height() > 0.
        && [rect.x0, rect.y0, rect.x1, rect.y1]
            .iter()
            .all(|edge| edge.abs() <= 1_048_576.))
    .then_some(rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scene;
    use kurbo::{Affine, Circle};

    #[test]
    fn bitmap_scissors_require_analytic_geometry() {
        let rect = Rect::new(0., 0., 48., 64.);
        let scale = Affine::scale_non_uniform(2., 3.);
        let rounded = Some(PrimitiveShape::RoundedRect(rect.to_rounded_rect(5.)));
        assert!(is_analytic_bitmap(Some(PrimitiveShape::Rect(rect)), scale));
        assert!(is_analytic_bitmap(rounded, Affine::scale(2.)));
        assert!(!is_analytic_bitmap(rounded, scale));
        assert!(!is_analytic_bitmap(
            Some(PrimitiveShape::Rect(rect)),
            Affine::rotate(0.4),
        ));
        assert!(!is_analytic_bitmap(None, Affine::IDENTITY));
    }

    #[test]
    fn clip_edit_tracks_several_rectangles_and_rejects_masks() {
        let rect = Rect::new(10., 20., 100., 100.);
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &rect);
        scene.push_clip_layer(Affine::IDENTITY, &Circle::new((60., 60.), 48.));
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(10., 20., 100., 103.));
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(110., 20., 200., 103.));
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(110., 20., 200., 100.));
        let mut candidate = ClipEdit::default();
        assert!(candidate.observe(&scene.commands[2], Some(&scene.commands[0])));
        assert!(candidate.observe(&scene.commands[3], Some(&scene.commands[4])));
        assert!(!candidate.observe(&scene.commands[1], None));
        let mut regions = DamageRects {
            limit: 8,
            ..Default::default()
        };
        candidate.add_damage(220, 120, &mut regions);
        assert_eq!(
            regions.rects(),
            &[
                Rect::new(8., 98., 102., 105.),
                Rect::new(108., 98., 202., 105.)
            ],
        );
    }
}
