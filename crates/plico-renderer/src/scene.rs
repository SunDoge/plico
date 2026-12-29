//! Paint helpers shared by the retained Tree and native widgets.

use std::sync::Arc;

use kurbo::{Affine, Rect, Shape, Stroke};
use peniko::{Color, Fill};

use crate::corner_shape::{corner_border, corner_shape};
use crate::style::CornerRadii;

use crate::{Scene, text::TextContext};

/// Snap each rectangle edge to the target pixel grid before presentation.
pub fn snap_box(rect: Rect, device_scale: f64) -> Rect {
    let scale = device_scale.max(f64::EPSILON);
    Rect::new(
        (rect.x0 * scale).round() / scale,
        (rect.y0 * scale).round() / scale,
        (rect.x1 * scale).round() / scale,
        (rect.y1 * scale).round() / scale,
    )
}

/// Quantize a positive border width to at least one physical pixel.
pub fn snap_border_width(width: f32, device_scale: f64) -> f32 {
    if width <= 0. {
        return 0.;
    }
    let scale = device_scale.max(f64::EPSILON);
    ((f64::from(width) * scale).round().max(1.) / scale) as f32
}

/// Paint a shaped layout as hinted Vello glyph runs at the final device scale.
pub fn draw_text_layout_into(
    scene: &mut Scene,
    tcx: &mut TextContext,
    layout: &Arc<parley::Layout<[u8; 4]>>,
    destination_to_output: Affine,
    text_to_output: Affine,
    device_scale: f64,
) {
    let text_transform = destination_to_output.inverse() * text_to_output;
    let transform = text_transform * Affine::scale(device_scale.recip());
    let glyphs = tcx.native_weight_glyph_scene_scaled(layout, device_scale);
    scene.append_scene((*glyphs).clone(), transform);
}

/// Untransformed outline shared by fills, inside borders and clips. Defaults to
/// continuous corners. Pass a radius or four independent [`CornerRadii`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxContour {
    rect: Rect,
    radii: CornerRadii,
    smoothing: f32,
}

impl BoxContour {
    /// Use the default continuous profile for these bounds and radii.
    pub fn new(rect: Rect, radii: impl Into<CornerRadii>) -> Self {
        Self {
            rect,
            radii: radii.into(),
            smoothing: 1.,
        }
    }

    plico_platform::builder_setters! {
        /// Choose zero for circular corners.
        smoothing(amount: f32) => smoothing = amount;
    }

    /// Construct the path fallback for drawing operations that need a [`Shape`].
    pub fn shape(self) -> crate::PaintShape {
        corner_shape(self.rect, self.radii, self.smoothing)
    }

    fn filled(self) -> crate::PaintShape {
        continuous_box(self.rect, self.radii, self.smoothing, 0.).unwrap_or_else(|| self.shape())
    }
}

impl Scene {
    /// Cast an outer shadow from already-snapped layout geometry, then apply
    /// the presentation transform without snapping it again.
    pub fn draw_outer_box_shadow(
        &mut self,
        transform: Affine,
        face: &impl Shape,
        shadow_rect: Rect,
        color: Color,
        profile: crate::ShadowProfile,
    ) {
        if shadow_rect.width() <= 0. || shadow_rect.height() <= 0. || color.components[3] <= 0. {
            return;
        }
        let outset = 4. * profile.std_dev + 1.;
        let extent = shadow_rect
            .inflate(outset, outset)
            .union(face.bounding_box().inflate(1., 1.));
        let mut outside = extent.to_path(0.1);
        let hole = face.to_path(0.1);
        let hole = if hole.area().signum() == outside.area().signum() {
            hole.reverse_subpaths()
        } else {
            hole
        };
        outside.extend(hole.elements().iter().copied());
        self.push_clip_layer(transform, &outside);
        self.box_shadow(
            transform,
            shadow_rect,
            color,
            profile,
            crate::ShadowKind::Outer { cutout: None },
        );
        self.pop_layer();
    }

    /// Cast an outer shadow without shading the rounded box that casts it.
    pub fn draw_outer_rounded_box_shadow(
        &mut self,
        transform: Affine,
        face: Rect,
        face_radius: f32,
        shadow_rect: Rect,
        color: Color,
        profile: crate::ShadowProfile,
    ) {
        let radii = CornerRadii::uniform(face_radius);
        if continuous_box(face, radii, profile.corner_smoothing, 0.).is_none() {
            self.draw_outer_box_shadow(
                transform,
                &corner_shape(face, radii, profile.corner_smoothing),
                shadow_rect,
                color,
                profile,
            );
            return;
        }
        if shadow_rect.width() <= 0. || shadow_rect.height() <= 0. || color.components[3] <= 0. {
            return;
        }
        self.box_shadow(
            transform,
            shadow_rect,
            color,
            profile,
            crate::ShadowKind::Outer {
                cutout: Some((face, f64::from(face_radius))),
            },
        );
    }

    /// Draw a solid box using analytical geometry when its corners allow it.
    pub fn draw_box_fill(&mut self, transform: Affine, contour: BoxContour, color: Color) {
        self.fill_paint_shape(Fill::NonZero, transform, color, None, contour.filled());
    }

    /// Clip later draws to the same contour used for the fill.
    pub fn push_box_clip(&mut self, transform: Affine, contour: BoxContour) {
        self.push_clip_shape(transform, contour.filled());
    }

    /// Draw a uniform border inside the same contour as the fill.
    /// `width` is the resolved logical width for the target pixel density.
    pub fn draw_inside_border(
        &mut self,
        transform: Affine,
        contour: BoxContour,
        width: f32,
        color: Color,
    ) {
        if width <= 0. || !width.is_finite() {
            return;
        }
        let BoxContour {
            rect,
            radii,
            smoothing,
        } = contour;
        if smoothing > 0. {
            let ring = continuous_box(rect, radii, smoothing, width)
                .unwrap_or_else(|| corner_border(rect, radii, smoothing, width));
            self.fill_paint_shape(Fill::EvenOdd, transform, color, None, ring);
        } else {
            let half = f64::from(width) / 2.;
            let inset = crate::corner_shape::inset_rect(rect, half);
            self.stroke_paint_shape(
                &Stroke::new(f64::from(width)),
                transform,
                color,
                corner_shape(inset, radii.inset(half as f32), smoothing).with_aligned_edges(),
            );
        }
    }
}

fn continuous_box(
    rect: Rect,
    radii: CornerRadii,
    smoothing: f32,
    width: f32,
) -> Option<crate::PaintShape> {
    let radius = radii.uniform_radius()?;
    let short = rect.width().min(rect.height());
    let long = rect.width().max(rect.height());
    // Preserve raster coverage on compact controls and narrow borders. Long
    // faces with room for the full corner can move fractionally without
    // rerasterizing a path. Use the same contour for fills, clips and casters.
    let fits = short >= 2. * crate::corner_shape::EXTENT * f64::from(radius);
    (smoothing.is_finite()
        && smoothing > 0.
        && radius.is_finite()
        && radius > 0.
        && rect.is_finite()
        && (short >= 32. || (width == 0. && long >= 32. && fits))
        // Circular capsules already have a pixel-snapped primitive fill.
        && (width > 0. || f64::from(radius) < short * 0.5))
        .then(|| {
            crate::PaintShape::continuous_box(crate::ContinuousBox {
                rect,
                radius,
                smoothing,
                width,
            })
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn narrow_faces_require_room_for_the_full_contour() {
        use super::{CornerRadii, Rect, continuous_box};

        for (w, h) in [(16., 96.), (96., 16.)] {
            let rect = Rect::new(0., 0., w, h);
            let face = |r| continuous_box(rect, CornerRadii::uniform(r), 1., 0.);
            assert!(face(4.).is_some());
            assert!(face(6.).is_none()); // adjacent continuous corners overlap
            assert!(face(8.).is_none()); // exact capsule
            assert!(continuous_box(rect, CornerRadii::uniform(4.), 1., 1.).is_none());
        }
        let small = Rect::new(0., 0., 16., 16.);
        assert!(continuous_box(small, CornerRadii::uniform(4.), 1., 0.).is_none());
    }

    #[test]
    fn box_clip_retains_continuous_geometry_and_the_original_fallback_path() {
        use super::{Affine, BoxContour, CornerRadii, Rect, Scene, corner_shape};
        use crate::PaintCommand;

        let rect = Rect::new(15.25, 8.5, 215.25, 408.5);
        let radii = CornerRadii::uniform(8.);
        let transform = Affine::scale(2.);
        let mut scene = Scene::new();
        scene.push_box_clip(transform, BoxContour::new(rect, radii));
        let [
            PaintCommand::PushClip {
                transform: actual,
                clip,
            },
        ] = scene.commands.as_slice()
        else {
            panic!("expected one clip command");
        };
        assert_eq!(*actual, transform);
        let geometry = clip.continuous_geometry().expect("retained box geometry");
        assert_eq!(geometry.rect, rect);
        assert_eq!(geometry.radius, 8.);
        assert_eq!(
            clip.clone().into_bez_path(),
            corner_shape(rect, radii, 1.).into_bez_path()
        );
    }
}
