//! Build a retained Wabou paint scene from the flattened layout list.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use taffy::NodeId;

use crate::Scene;
use crate::corner_shape::{corner_border, corner_shape};
use kurbo::{Affine, Rect, Shape, Stroke};
use peniko::{BlendMode, Color, Fill};

use crate::layout::PlacedNode;
use crate::scrollbar::{ScrollAxis, thumb as scrollbar_thumb, track as scrollbar_track};
use crate::style::{
    CornerRadii, IrLength, MotionTransform, Paint, PaintFlags, PaintTransform, Shadow,
};
use crate::text::TextContext;

mod picture;
use picture::draw_picture;

/// Resolve the node-local static CSS and runtime affine transforms separately.
pub fn resolve_local_transforms(node: &PlacedNode) -> (Affine, Affine) {
    let [x0, y0, x1, y1] = node.rect;
    let resolve = |length: &IrLength, size: f32| match length {
        IrLength::Px { value } => *value as f64,
        IrLength::Percent { value } => (*value * size) as f64,
        IrLength::Auto => 0.0,
    };
    let mut static_transform = Affine::IDENTITY;
    for transform in &node.paint.transform {
        static_transform *= match transform {
            PaintTransform::Translate(x, y) => {
                Affine::translate((resolve(x, x1 - x0), resolve(y, y1 - y0)))
            }
            PaintTransform::Scale(x, y) => Affine::scale_non_uniform(*x as f64, *y as f64),
            PaintTransform::Rotate(angle) => Affine::rotate(*angle as f64),
            PaintTransform::Skew(x, y) => Affine::skew(*x as f64, *y as f64),
            PaintTransform::Matrix(matrix) => Affine::new(matrix.map(f64::from)),
        };
    }
    let presented = match node.paint.motion_transform {
        MotionTransform::Affine(matrix) => Some(matrix),
        _ => node.paint.runtime_transform,
    };
    let presented_transform = presented.map_or(Affine::IDENTITY, |matrix| {
        Affine::new(matrix.map(f64::from))
    });
    (static_transform, presented_transform)
}

/// Resolve static CSS and host-driven runtime state into window coordinates.
pub fn resolve_node_transform(node: &PlacedNode, parent_transform: Affine) -> Affine {
    // Most nodes carry no authored or presentation transform. As in MyGO's
    // Painter.add identity fast path, keep those nodes on the parent's matrix
    // without building and multiplying two origin translations plus identities.
    if node.paint.transform.is_empty()
        && !matches!(node.paint.motion_transform, MotionTransform::Affine(_))
        && node.paint.runtime_transform.is_none()
    {
        return parent_transform;
    }
    let [x0, y0, x1, y1] = node.rect;
    let rect = Rect::new(x0 as f64, y0 as f64, x1 as f64, y1 as f64);
    let resolve = |length: &IrLength, size: f32| match length {
        IrLength::Px { value } => f64::from(*value),
        IrLength::Percent { value } => f64::from(*value * size),
        IrLength::Auto => 0.0,
    };
    let (static_transform, runtime_transform) = resolve_local_transforms(node);
    let origin = kurbo::Vec2::new(
        rect.x0 + resolve(&node.paint.transform_origin[0], x1 - x0),
        rect.y0 + resolve(&node.paint.transform_origin[1], y1 - y0),
    );
    parent_transform
        * Affine::translate(origin)
        * static_transform
        * runtime_transform
        * Affine::translate(-origin)
}

fn widget_clip(node: &PlacedNode) -> Option<([f32; 4], CornerRadii)> {
    let [x0, y0, x1, y1] = node.rect;
    let [top, right, bottom, left] = node.border_widths;
    let radii = node.paint.border_radii;
    if radii.max() > 0.0 && !node.paint.flags.contains(PaintFlags::WIDGET_OVERFLOW) {
        let border_inset = top.max(right).max(bottom).max(left);
        return Some((
            [x0 + left, y0 + top, x1 - right, y1 - bottom],
            radii.inset(border_inset),
        ));
    }
    node.own_clip.map(|clip| (clip, node.own_clip_radii))
}

fn shadow_geometry(rect: Rect, node_radius: f64, shadow: &Shadow) -> (Rect, f64, f64) {
    let spread = f64::from(shadow.spread);
    let shadow_rect = Rect::new(
        rect.x0 + f64::from(shadow.offset_x) - spread,
        rect.y0 + f64::from(shadow.offset_y) - spread,
        rect.x1 + f64::from(shadow.offset_x) + spread,
        rect.y1 + f64::from(shadow.offset_y) + spread,
    );
    let radius = shadow
        .radius
        .map(f64::from)
        .unwrap_or_else(|| (node_radius + spread).max(0.0));
    (shadow_rect, radius, f64::from(shadow.std_dev))
}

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

fn local_snapped_rect(rect: Rect, transform: Affine, scale: f64) -> Option<(Rect, Affine)> {
    let [a, b, c, d, tx, ty] = transform.as_coeffs();
    if !scale.is_finite() || scale <= 0. || [a, b, c, d] != [scale, 0., 0., scale] {
        return None;
    }
    // Subtract in physical pixels so the contour dimensions are independent
    // of the rounded logical origin. Keep the additional presentation phase.
    let [left, top, right, bottom] =
        [rect.x0, rect.y0, rect.x1, rect.y1].map(|edge| (edge * scale).round());
    let local = Rect::new(0., 0., (right - left) / scale, (bottom - top) / scale);
    let placement = Affine::new([a, b, c, d, tx + left, ty + top]);
    Some((local, placement))
}

fn push_node_clip(
    scene: &mut Scene,
    rect: Rect,
    radii: CornerRadii,
    smoothing: f32,
    transform: Affine,
    scale: f64,
) {
    if radii.max() > 0.
        && smoothing > 0.
        && let Some((local, placement)) = local_snapped_rect(rect, transform, scale)
    {
        let contour = corner_shape(local, radii, smoothing);
        if contour.primitive().is_none() {
            scene.push_clip_shape(placement, contour);
            return;
        }
    }
    scene.push_clip_shape(transform, corner_shape(rect, radii, smoothing));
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
        self.box_shadow(transform, shadow_rect, color, profile, false);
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
        self.commands.push(crate::PaintCommand::BoxShadow {
            transform,
            rect: shadow_rect,
            brush: color,
            radius: profile.radius,
            std_dev: profile.std_dev,
            corner_smoothing: profile.corner_smoothing,
            snap_to_pixels: false,
            cast: Some((face, f64::from(face_radius))),
        });
    }

    /// Draw a solid box using analytical geometry when its corners allow it.
    pub fn draw_box_fill(
        &mut self,
        transform: Affine,
        rect: Rect,
        radii: CornerRadii,
        smoothing: f32,
        color: Color,
    ) {
        let shape = continuous_box(rect, radii, smoothing, 0.)
            .unwrap_or_else(|| corner_shape(rect, radii, smoothing));
        self.fill_paint_shape(Fill::NonZero, transform, color, None, shape);
    }

    /// Clip later draws to a box while preserving its analytical geometry.
    pub fn push_box_clip(
        &mut self,
        transform: Affine,
        rect: Rect,
        radii: CornerRadii,
        smoothing: f32,
    ) {
        let shape = continuous_box(rect, radii, smoothing, 0.)
            .unwrap_or_else(|| corner_shape(rect, radii, smoothing));
        self.push_clip_shape(transform, shape);
    }

    /// Draw a uniform border inside the same contour as the fill.
    /// `width` is the resolved logical width for the target pixel density.
    pub fn draw_inside_border(
        &mut self,
        transform: Affine,
        rect: Rect,
        radii: CornerRadii,
        smoothing: f32,
        width: f32,
        color: Color,
    ) {
        if width <= 0. || !width.is_finite() {
            return;
        }
        if smoothing > 0. {
            let ring = continuous_box(rect, radii, smoothing, width)
                .unwrap_or_else(|| corner_border(rect, radii, smoothing, width));
            self.fill_paint_shape(Fill::EvenOdd, transform, color, None, ring);
        } else {
            let half = f64::from(width) / 2.;
            let inset = Rect::new(
                rect.x0 + half,
                rect.y0 + half,
                (rect.x1 - half).max(rect.x0 + half),
                (rect.y1 - half).max(rect.y0 + half),
            );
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
    let radius = radii.top_left;
    (smoothing.is_finite()
        && smoothing > 0.
        && radius.is_finite()
        && radius > 0.
        && radius == radii.top_right
        && radius == radii.bottom_right
        && radius == radii.bottom_left
        && rect.is_finite()
        // Small controls and scroll rows use pixel-sensitive raster coverage.
        // Keep their existing edge samples when the path raster is already small.
        && rect.width().min(rect.height()) >= 32.
        // Circular capsules already have a pixel-snapped primitive fill.
        && (width > 0. || f64::from(radius) < rect.width().min(rect.height()) * 0.5))
        .then(|| {
            crate::PaintShape::continuous_box(crate::ContinuousBox {
                rect,
                radius,
                smoothing,
                width,
            })
        })
}

/// Quantize a positive border width to at least one physical pixel.
pub fn snap_border_width(width: f32, device_scale: f64) -> f32 {
    if width <= 0. {
        return 0.;
    }
    let scale = device_scale.max(f64::EPSILON);
    ((f64::from(width) * scale).round().max(1.) / scale) as f32
}

fn snap_offset(offset: f32, device_scale: f64) -> f64 {
    let scale = device_scale.max(f64::EPSILON);
    (f64::from(offset) * scale).round() / scale
}

fn snap_local_box(rect: Rect, origin: [f32; 2], device_scale: f64) -> Rect {
    let offset = kurbo::Vec2::new(f64::from(origin[0]), f64::from(origin[1]));
    snap_box(rect + offset, device_scale) - offset
}

fn visual_bounds(node: &PlacedNode) -> Rect {
    let [x0, y0, x1, y1] = node.rect;
    let border_box = Rect::new(x0 as f64, y0 as f64, x1 as f64, y1 as f64);
    let outline = f64::from((node.paint.outline_width + node.paint.outline_offset.abs()).max(0.0));
    let joined_border = node
        .paint
        .flags
        .joined_edge()
        .filter(|_| outline > 0.)
        .map_or(0., |edge| f64::from(edge.border_width()));
    let mut bounds = border_box.inflate(outline + joined_border, outline + joined_border);
    if let Some(local) = node.paint.widget.as_ref().and_then(|widget| {
        if let Some(ink) = widget.local_ink_bounds() {
            // Retain overhanging label glyphs around a measured control box.
            if node.paint.text.is_some() {
                let overhang = f64::from(node.paint.font_size.max(0.));
                bounds = bounds.inflate(overhang, overhang);
            }
            Some(ink)
        } else {
            let crate::PaintCommand::PushClip { transform, clip } = widget.commands.first()? else {
                return None;
            };
            Some(transform.transform_rect_bbox(clip.bounding_box()))
        }
    }) {
        bounds = bounds.union(
            local
                + kurbo::Vec2::new(
                    f64::from(node.content_origin[0]),
                    f64::from(node.content_origin[1]),
                ),
        );
    }
    for shadow in node.paint.shadows.iter().filter(|s| !s.inset) {
        let (shadow_rect, _, std_dev) =
            shadow_geometry(border_box, f64::from(node.paint.border_radii.max()), shadow);
        let blur_extent = std_dev * 3.0;
        bounds = bounds.union(shadow_rect.inflate(blur_extent, blur_extent));
    }
    let sigma = node.paint.foreground_blur;
    if sigma.is_finite() && sigma > 0. {
        bounds = bounds.inflate(
            f64::from(sigma.min(64.)) * 3.,
            f64::from(sigma.min(64.)) * 3.,
        );
    }
    bounds
}

fn paint_is_cullable(node: &PlacedNode) -> bool {
    node.paint.vector_path.is_none()
        && node.paint.widget.as_ref().is_none_or(|widget| {
            widget.local_ink_bounds().is_some()
                || matches!(
                    widget.commands.first(),
                    Some(crate::PaintCommand::PushClip { .. })
                )
        })
}

fn paints_viewport(node: &PlacedNode, transform: Affine, viewport: Rect) -> bool {
    if !paint_is_cullable(node) {
        return true;
    }
    let bounds = transform.transform_rect_bbox(visual_bounds(node));
    bounds.width() > 0.
        && bounds.height() > 0.
        && bounds.x1 >= viewport.x0
        && bounds.x0 <= viewport.x1
        && bounds.y1 >= viewport.y0
        && bounds.y0 <= viewport.y1
}

fn rect_intersects(bounds: Rect, clip: Rect) -> bool {
    bounds.width() > 0.
        && bounds.height() > 0.
        && bounds.x1 >= clip.x0
        && bounds.x0 <= clip.x1
        && bounds.y1 >= clip.y0
        && bounds.y0 <= clip.y1
}

#[derive(Clone, Copy)]
struct SubtreeInk {
    own: Rect,
    ink: Rect,
    end: usize,
    has_ink: bool,
    own_cullable: bool,
    cullable: bool,
}

/// An opening synchronized to the native platform view's window coordinates.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmbeddedViewOpening {
    pub frame: [f64; 4],
    pub layout_size: [f64; 2],
    pub radii: [f64; 4],
}

/// Reusable allocation for presented scene encoding.
///
/// Hosts should keep one per retained scene source. The contents are transient
/// and never part of a cached scene snapshot.
#[derive(Default)]
pub struct SceneScratch {
    subtree_ink: Vec<SubtreeInk>,
    subtree_stack: Vec<usize>,
    text_raster: TextRasterWatch,
    embedded_view_openings: HashMap<NodeId, EmbeddedViewOpening>,
}

impl SceneScratch {
    /// Install the openings for this frame. Changed openings invalidate cached fragments.
    #[doc(hidden)]
    pub fn set_embedded_view_openings(
        &mut self,
        openings: HashMap<NodeId, EmbeddedViewOpening>,
    ) -> bool {
        if self.embedded_view_openings == openings {
            return false;
        }
        self.embedded_view_openings = openings;
        true
    }

    /// The next frame restores the exact text density if the scale has settled.
    pub fn text_raster_needs_frame(&self) -> bool {
        self.text_raster.bucketed != 0
    }
}

#[derive(Default)]
struct TextRasterWatch {
    frame: u64,
    scales: HashMap<NodeId, (u64, [f64; 2])>,
    bucketed: usize,
}

impl TextRasterWatch {
    fn begin_frame(&mut self) {
        self.frame += 1;
        self.bucketed = 0;
    }

    fn density(
        &mut self,
        id: NodeId,
        scale: [f64; 2],
        device: f64,
        em: f64,
        translucent: bool,
    ) -> Option<f64> {
        let previous = self.scales.insert(id, (self.frame, scale));
        // A staggered fade may enter the scene partway through scaling, with
        // no previous visible sample. Give it the same bucket as its peers.
        if previous.map_or(!translucent, |(_, last)| last == scale) {
            return None;
        }
        // MyGO ui/rasterscale.go (MIT, 74c3f26d): eight steps per octave,
        // rounding up with a small allowance for transform rounding.
        let ideal = scale[0].max(scale[1]).clamp(0.125, 8.);
        let bucket = ((ideal.log2() * 8. - 0.05).ceil() / 8.).exp2();
        let limit = (512. / (em * device)).clamp(1., 8.);
        let density = bucket.min(limit) * device;
        if density == scale[0] * device {
            return None;
        }
        self.bucketed += 1;
        Some(density)
    }

    fn finish_frame(&mut self) {
        self.scales.retain(|_, (last, _)| *last == self.frame);
    }
}

/// Paint fragments for layout-stable frames. Each entry is balanced on its own
/// and shares command storage with its parent fragment and previously emitted scenes.
#[doc(hidden)]
#[derive(Default)]
pub struct SceneParts {
    by_node: HashMap<NodeId, ScenePart>,
    leaf_run_owners: HashMap<NodeId, NodeId>,
    hosted_runs: Option<hosted_runs::HostedSiblingRuns>,
    viewport: Option<(u32, u32, u64)>,
    scroll_roots: Vec<NodeId>,
    scroll_ancestors: Vec<NodeId>,
    pub rebuilt: usize,
    pub reused: usize,
}

mod hosted_runs;

impl SceneParts {
    #[doc(hidden)]
    pub fn contains_scroll_root(&self, id: NodeId) -> bool {
        self.scroll_roots.contains(&id)
    }

    /// Clear retained paint on the next encode, keeping the paint order of
    /// the declared scroll roots.
    #[doc(hidden)]
    pub fn invalidate(&mut self) {
        self.viewport = None;
    }

    /// Keep moving ports and their enclosing clips in the main paint stream.
    pub fn set_scroll_roots(&mut self, roots: &[NodeId], ancestors: impl Iterator<Item = NodeId>) {
        if self.scroll_roots != roots {
            self.viewport = None;
            self.hosted_runs = None;
            self.scroll_roots.clear();
            self.scroll_roots.extend_from_slice(roots);
        }
        self.scroll_ancestors.clear();
        self.scroll_ancestors.extend(ancestors);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct TextRaster {
    factor: f64,
    phase: [f64; 2],
}

impl TextRaster {
    const RESTING: Self = Self {
        factor: 1.,
        phase: [0.; 2],
    };
}

#[derive(Clone)]
struct ScenePart {
    scene: Scene,
    end: usize,
    clip: Rect,
    transform: Affine,
    world_opacity: f32,
    inherited_text: TextRaster,
    run_parent_transform: Option<Affine>,
    text_needs_frame: bool,
}

fn prepare_subtree_ink(nodes: &[PlacedNode], out: &mut Vec<SubtreeInk>, stack: &mut Vec<usize>) {
    fn close(nodes: &[PlacedNode], out: &mut [SubtreeInk], stack: &mut Vec<usize>, end: usize) {
        let index = stack.pop().unwrap();
        out[index].end = end;
        let sigma = nodes[index].paint.foreground_blur;
        if out[index].has_ink && sigma.is_finite() && sigma > 0. {
            let extent = f64::from(sigma.min(64.)) * 3.;
            out[index].ink = out[index].ink.inflate(extent, extent);
        }
        if let Some(&parent) = stack.last() {
            let child = out[index];
            out[parent].cullable &= child.cullable;
            if child.has_ink {
                if out[parent].has_ink {
                    out[parent].ink = out[parent].ink.union(child.ink);
                } else {
                    out[parent].ink = child.ink;
                    out[parent].has_ink = true;
                }
            }
        }
    }

    out.clear();
    stack.clear();
    out.reserve(nodes.len().saturating_sub(out.capacity()));
    for (index, node) in nodes.iter().enumerate() {
        while stack
            .last()
            .is_some_and(|&open| nodes[open].depth >= node.depth)
        {
            close(nodes, out, stack, index);
        }
        let own = node
            .world_transform
            .transform_rect_bbox(visual_bounds(node));
        let finite = [own.x0, own.y0, own.x1, own.y1]
            .into_iter()
            .all(f64::is_finite);
        // Typed vector paths and unclipped widget fragments are intentionally
        // unconstrained by the layout box. Until their exact bounds are
        // retained, treat the node and its ancestors like MyGO's noCull
        // elements.
        let own_cullable = finite && paint_is_cullable(node);
        let visible = finite
            && own.width() > 0.
            && own.height() > 0.
            && node.world_opacity > 0.
            && node.paint.motion_opacity.unwrap_or(1.).clamp(0., 1.) > 0.;
        out.push(SubtreeInk {
            own,
            ink: own,
            end: nodes.len(),
            has_ink: visible,
            own_cullable,
            cullable: own_cullable,
        });
        stack.push(index);
    }
    while !stack.is_empty() {
        close(nodes, out, stack, nodes.len());
    }
}

fn should_prepare_subtree_ink(nodes: &[PlacedNode], viewport: Rect) -> bool {
    const SAMPLES: usize = 32;
    if nodes.len() < 64 || !nodes.windows(2).any(|pair| pair[1].depth > pair[0].depth) {
        return false;
    }
    let samples = nodes.len().min(SAMPLES);
    let mut outside = 0;
    for sample in 0..samples {
        let index = sample * (nodes.len() - 1) / (samples - 1);
        let node = &nodes[index];
        outside += usize::from(
            node.world_opacity <= 0. || !paints_viewport(node, node.world_transform, viewport),
        );
    }
    // The prepass pays for itself when it can skip a material fraction of
    // nested entries. Near-fully-visible scenes keep the direct encoder.
    outside * 4 >= samples
}

// A transformed clip's bounding box is conservative: rounded corners and
// rotated edges may leave extra work, but cannot hide visible descendants.
fn clip_bounds(clip: [f32; 4], transform: Affine) -> Option<Rect> {
    let rect = Rect::new(
        clip[0] as f64,
        clip[1] as f64,
        clip[2] as f64,
        clip[3] as f64,
    );
    if clip.iter().all(|v| v.is_finite()) {
        return Some(transform.transform_rect_bbox(rect));
    }
    let [a, b, c, d, e, f] = transform.as_coeffs();
    if b != 0.0 || c != 0.0 {
        return None;
    }
    let axis = |lo: f64, hi: f64, scale: f64, offset: f64| {
        if scale == 0.0 {
            (offset, offset)
        } else {
            let x = lo * scale + offset;
            let y = hi * scale + offset;
            (x.min(y), x.max(y))
        }
    };
    let (x0, x1) = axis(rect.x0, rect.x1, a, e);
    let (y0, y1) = axis(rect.y0, rect.y1, d, f);
    Some(Rect::new(x0, y0, x1, y1))
}

fn draw_scrollbars(
    scene: &mut Scene,
    node: &PlacedNode,
    transform: Affine,
    device_scale: f64,
) -> usize {
    let mut horizontal_overlay = scene.commands.len();
    if node.scroll.opacity <= 0.0 {
        return horizontal_overlay;
    }
    let style = node.paint.scrollbar_style();
    let fade = |color: Color| {
        let rgba = color.to_rgba8();
        Color::from_rgba8(
            rgba.r,
            rgba.g,
            rgba.b,
            ((rgba.a as f32) * node.scroll.opacity) as u8,
        )
    };
    for axis in [ScrollAxis::Vertical, ScrollAxis::Horizontal] {
        if axis == ScrollAxis::Horizontal {
            horizontal_overlay = scene.commands.len();
        }
        if let Some(track) = scrollbar_track(node, axis) {
            let track = snap_box(track, device_scale);
            scene.fill(
                Fill::NonZero,
                transform,
                fade(style.track_color),
                None,
                &track,
            );
        }
        let Some(raw_rect) = scrollbar_thumb(node, axis) else {
            continue;
        };
        let radius = if style.radius < 0.0 {
            match axis {
                ScrollAxis::Horizontal => raw_rect.height() * 0.5,
                ScrollAxis::Vertical => raw_rect.width() * 0.5,
            }
        } else {
            f64::from(style.radius)
        };
        let rect = snap_box(raw_rect, device_scale);
        let color = match node.scroll.interaction {
            2 => style.active_color,
            1 => style.hover_color,
            _ => style.thumb_color,
        };
        scene.fill(
            Fill::NonZero,
            transform,
            fade(color),
            None,
            &rect.to_rounded_rect(radius),
        );
    }
    horizontal_overlay
}

fn draw_outline(
    scene: &mut Scene,
    paint: &Paint,
    rect: Rect,
    radii: CornerRadii,
    transform: Affine,
    device_scale: f64,
    opacity: f32,
) {
    if paint.outline_width > 0.0
        && let Some(color) = paint.outline_color
    {
        let width = f64::from(snap_border_width(paint.outline_width, device_scale));
        let expansion = f64::from(paint.outline_offset + paint.outline_width);
        let outer = snap_box(rect.inflate(expansion, expansion), device_scale);
        if outer.width() > 0. && outer.height() > 0. {
            let outer_radii = radii.expand(expansion as f32);
            let mut ring = corner_shape(outer, outer_radii, paint.corner_smoothing).into_bez_path();
            let inner = Rect::new(
                outer.x0 + width,
                outer.y0 + width,
                outer.x1 - width,
                outer.y1 - width,
            );
            if inner.width() > 0. && inner.height() > 0. {
                ring.extend(
                    corner_shape(
                        inner,
                        outer_radii.inset(width as f32),
                        paint.corner_smoothing,
                    )
                    .into_bez_path()
                    .elements()
                    .iter()
                    .copied(),
                );
            }
            scene.fill(
                Fill::EvenOdd,
                transform,
                color.multiply_alpha(opacity),
                None,
                &ring,
            );
        }
    }
}

/// Project a focused segment out of its parent's clip and over its siblings.
/// The reference box includes the parent's border along the outside edges.
fn draw_joined_outline(scene: &mut Scene, node: &PlacedNode, transform: Affine, device_scale: f64) {
    let paint = &node.paint;
    let Some(edge) = paint.flags.joined_edge() else {
        return;
    };
    let [left, top, right, bottom] = node.rect.map(f64::from);
    let border = f64::from(edge.border_width());
    let rect = snap_box(
        Rect::new(
            left - if edge.outer_right() { 0. } else { border },
            top - border,
            right + if edge.outer_right() { border } else { 0. },
            bottom + border,
        ),
        device_scale,
    );
    let radii = CornerRadii::outside(
        paint.border_radii.max() + edge.border_width(),
        edge.outer_right(),
    );
    let opacity = paint.opacity * paint.motion_opacity.unwrap_or(1.).clamp(0., 1.);
    draw_outline(scene, paint, rect, radii, transform, device_scale, opacity);
}

fn draw_node_box(scene: &mut Scene, node: &PlacedNode, transform: Affine, device_scale: f64) {
    let [x0, y0, x1, y1] = node.rect;
    // MyGO ui/paint.go snaps each edge in layout space before attaching the
    // presentation transform. The backend must keep the resulting displacement.
    let rect = snap_box(
        Rect::new(f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1)),
        device_scale,
    );
    let radii = node.paint.border_radii;
    for shadow in node.paint.shadows.iter().filter(|s| !s.inset) {
        let (shadow_rect, radius, std_dev) = shadow_geometry(rect, f64::from(radii.max()), shadow);
        let shadow_rect = snap_box(shadow_rect, device_scale);
        // Keep the shadow out of translucent content using the same face contour.
        scene.draw_outer_box_shadow(
            transform,
            &corner_shape(rect, radii, node.paint.corner_smoothing),
            shadow_rect,
            shadow.color,
            crate::ShadowProfile {
                radius,
                std_dev,
                corner_smoothing: node.paint.corner_smoothing,
            },
        );
    }
    if let Some(background) = node.paint.background {
        let [a, b, c, d, _, _] = transform.as_coeffs();
        let uniform = radii.top_left == radii.top_right
            && radii.top_left == radii.bottom_right
            && radii.top_left == radii.bottom_left;
        if uniform
            && node.paint.corner_smoothing > 0.
            && radii.max() > 0.
            && a > 0.
            && (a - d).abs() < 1e-9
            && b.abs() < 1e-9
            && c.abs() < 1e-9
        {
            // A zero-sigma contour is a solid fill. The analytical contour
            // backend batches these without a separate raster/texture per tile;
            // other backends retain the same compatible continuous geometry.
            scene.box_shadow(
                transform,
                rect,
                background,
                crate::ShadowProfile {
                    radius: f64::from(radii.max()),
                    std_dev: 0.,
                    corner_smoothing: node.paint.corner_smoothing,
                },
                false,
            );
        } else {
            scene.fill_paint_shape(
                Fill::NonZero,
                transform,
                background,
                None,
                corner_shape(rect, radii, node.paint.corner_smoothing).with_aligned_edges(),
            );
        }
    }
    let decoration = node.paint.box_decoration.as_deref();
    if let Some((angle_deg, start, end)) = decoration.and_then(|d| d.background_gradient) {
        let rad = f64::from(angle_deg).to_radians();
        let dx = rad.sin();
        let dy = -rad.cos();
        let cx = (rect.x0 + rect.x1) * 0.5;
        let cy = (rect.y0 + rect.y1) * 0.5;
        let half_len = (rect.width() * dx.abs() + rect.height() * dy.abs()) * 0.5;
        let p0 = (cx - dx * half_len, cy - dy * half_len);
        let p1 = (cx + dx * half_len, cy + dy * half_len);
        let gradient = peniko::Gradient::new_linear(p0, p1).with_stops([start, end]);
        scene.fill_paint_shape(
            Fill::NonZero,
            transform,
            &gradient,
            None,
            corner_shape(rect, radii, node.paint.corner_smoothing).with_aligned_edges(),
        );
    }
    for shadow in node
        .paint
        .shadows
        .iter()
        .filter(|s| s.inset && s.color.components[3] > 0.)
    {
        // MyGO/CSS inset: positive spread contracts the hole, then blur its
        // complement. Clip to the same contour as the background.
        let spread = f64::from(shadow.spread);
        let offset_x = snap_offset(shadow.offset_x, device_scale);
        let offset_y = snap_offset(shadow.offset_y, device_scale);
        let hole = Rect::new(
            rect.x0 + offset_x + spread,
            rect.y0 + offset_y + spread,
            rect.x1 + offset_x - spread,
            rect.y1 + offset_y - spread,
        );
        let radius = shadow
            .radius
            .map(f64::from)
            .unwrap_or_else(|| (f64::from(radii.max()) - spread).max(0.));
        scene.push_clip_layer(
            transform,
            &corner_shape(rect, radii, node.paint.corner_smoothing),
        );
        scene.draw_inset_box_shadow_profile(
            transform,
            rect,
            hole,
            shadow.color,
            crate::ShadowProfile {
                radius,
                std_dev: f64::from(shadow.std_dev),
                corner_smoothing: node.paint.corner_smoothing,
            },
        );
        scene.pop_layer();
    }
    if node.paint.flags.joined_edge().is_none() {
        draw_outline(scene, &node.paint, rect, radii, transform, device_scale, 1.);
    }
    let Some((_, border_color)) = node.paint.border else {
        return;
    };
    // MyGO snaps declared border widths independently of the box position.
    // Taffy's rounded layout insets vary by side when the box starts on a
    // fractional coordinate, even when all four declared widths are equal.
    let [top, right, bottom, left] = node
        .paint_border_widths
        .map(|width| snap_border_width(width, device_scale));
    let edge_colors = decoration.and_then(|d| d.border_edge_colors.as_ref());
    let top_color = edge_colors
        .and_then(|edges| edges[0])
        .unwrap_or(border_color);
    if top > 0.0
        && top == right
        && top == bottom
        && top == left
        && edge_colors.is_none_or(|edges| {
            edges[1..]
                .iter()
                .all(|color| color.unwrap_or(border_color) == top_color)
        })
    {
        // Keep the continuous outer contour and inner border edge in the same
        // local coordinates so the raster can be reused when the box moves.
        let (rect, transform) = if node.paint.corner_smoothing > 0. {
            local_snapped_rect(rect, transform, device_scale).unwrap_or((rect, transform))
        } else {
            (rect, transform)
        };
        scene.draw_inside_border(
            transform,
            rect,
            radii,
            node.paint.corner_smoothing,
            top,
            top_color,
        );
        return;
    }
    // Side-specific utility borders must not turn into a uniform rectangle.
    // Clip their straight center lines to the outer rounded border box. Without
    // this, a single `border-t`/`border-r` reaches the rectangular corner even
    // though the node background and contents follow `border-radius`.
    let clips_to_rounded_border = radii.max() > 0.0;
    if clips_to_rounded_border {
        scene.push_clip_layer(
            transform,
            &corner_shape(rect, radii, node.paint.corner_smoothing),
        );
    }
    let (x0, y0, x1, y1) = (
        rect.x0 as f32,
        rect.y0 as f32,
        rect.x1 as f32,
        rect.y1 as f32,
    );
    let [_, right_color, bottom_color, left_color] = edge_colors
        .map_or([border_color; 4], |edges| {
            edges.map(|color| color.unwrap_or(border_color))
        });
    let sides = [
        (top, top_color, (x0, y0 + top * 0.5), (x1, y0 + top * 0.5)),
        (
            right,
            right_color,
            (x1 - right * 0.5, y0),
            (x1 - right * 0.5, y1),
        ),
        (
            bottom,
            bottom_color,
            (x0, y1 - bottom * 0.5),
            (x1, y1 - bottom * 0.5),
        ),
        (
            left,
            left_color,
            (x0 + left * 0.5, y0),
            (x0 + left * 0.5, y1),
        ),
    ];
    for (width, color, from, to) in sides {
        if width > 0.0 {
            let line = kurbo::Line::new(
                (f64::from(from.0), f64::from(from.1)),
                (f64::from(to.0), f64::from(to.1)),
            );
            scene.stroke(
                &Stroke::new(f64::from(width)),
                transform,
                color,
                None,
                &line,
            );
        }
    }
    if clips_to_rounded_border {
        scene.pop_layer();
    }
}

fn draw_vector_path(scene: &mut Scene, node: &PlacedNode, transform: Affine) {
    let Some(vector) = &node.paint.vector_path else {
        return;
    };
    let local = transform
        * Affine::translate((
            f64::from(node.content_origin[0]),
            f64::from(node.content_origin[1]),
        ));
    if let Some(fill) = vector.fill {
        scene.fill(
            if vector.even_odd {
                Fill::EvenOdd
            } else {
                Fill::NonZero
            },
            local,
            fill,
            None,
            vector.path.as_ref(),
        );
    }
    if let Some(stroke) = vector.stroke {
        scene.stroke(
            &vector.stroke_style,
            local,
            stroke,
            None,
            vector.path.as_ref(),
        );
    }
}

fn draw_text_at_raster_scale(scene: &mut Scene, tcx: &mut TextContext, enc: &EncodeCtx<'_>) {
    let &EncodeCtx {
        node,
        node_transform: transform,
        device_scale,
        raster_factor,
        text_phase,
        raster_density,
        ..
    } = enc;
    if tcx.uses_native_paragraph(&node.paint) {
        let Some(request) = node_paragraph_request(tcx, node) else {
            return;
        };
        let origin = transform
            * Affine::translate((node.content_origin[0] as f64, node.content_origin[1] as f64));
        for &[x0, y0, x1, y1] in node.paint.selection_rects.iter() {
            let rect = snap_local_box(
                Rect::new(x0 as f64, y0 as f64, x1 as f64, y1 as f64),
                node.content_origin,
                device_scale,
            );
            scene.fill(
                Fill::NonZero,
                origin,
                Color::from_rgba8(59, 130, 246, 105),
                None,
                &rect,
            );
        }
        // Measurements and hit-testing populate the host's shared paragraph cache.
        let paragraph = tcx.native_paragraph(request.clone());
        if node.paint.flags.contains(PaintFlags::UNDERLINE)
            && let Some(paragraph) = paragraph
        {
            let metrics = paragraph.metrics();
            for [x0, y0, x1, y1] in paragraph.selection_rects(0..request.text.len()) {
                let baseline = metrics
                    .baselines
                    .into_iter()
                    .flatten()
                    .find(|baseline| (y0..y1).contains(baseline))
                    .unwrap_or(y1 - request.font_size * 0.2);
                draw_underline(scene, node, origin, x0, x1, baseline);
            }
        }
        let raster_density = raster_density.or_else(|| {
            if raster_factor == 1. {
                return None;
            }
            let [a, b, c, d, _, _] = origin.as_coeffs();
            (a > 0. && (a - d).abs() < 1e-9 && b.abs() < 1e-9 && c.abs() < 1e-9)
                .then(|| (a * raster_factor * 10000.).round() / 10000.)
        });
        let [a, b, c, d, _, _] = origin.as_coeffs();
        // MyGO 8c9f7d31 fits resting text to the device grid and paints
        // scaled text from outlines without changing its layout.
        let raster_unhinted = [a, b, c, d] != [device_scale, 0., 0., device_scale]
            && ((a.hypot(b) - device_scale).abs() > 1e-9
                || (c.hypot(d) - device_scale).abs() > 1e-9);
        let request = if raster_density.is_some() || raster_unhinted {
            let mut request = (*request).clone();
            request.raster_scale_hint = raster_density;
            request.raster_unhinted = raster_unhinted;
            Arc::new(request)
        } else {
            request
        };
        if text_phase == [0.; 2] {
            scene.draw_paragraph(request, origin);
        } else {
            scene.commands.push(crate::PaintCommand::MovingParagraph {
                request,
                transform: origin,
                offset: text_phase.map(|offset| offset * device_scale),
            });
        }
        return;
    }
    let Some(layout) = layout_node_text(tcx, node) else {
        return;
    };

    let origin = Affine::translate((
        f64::from(node.content_origin[0]),
        f64::from(node.content_origin[1]),
    ));
    for &[x0, y0, x1, y1] in node.paint.selection_rects.iter() {
        let rect = snap_local_box(
            Rect::new(f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1)),
            node.content_origin,
            device_scale,
        );
        scene.fill(
            Fill::NonZero,
            transform * origin,
            Color::from_rgba8(59, 130, 246, 105),
            None,
            &rect,
        );
    }
    let text_transform = transform * origin;
    if node.paint.flags.contains(PaintFlags::UNDERLINE) {
        for line in layout.lines() {
            let metrics = line.metrics();
            draw_underline(
                scene,
                node,
                text_transform,
                metrics.offset,
                metrics.offset + metrics.advance - metrics.hanging_advance,
                metrics.baseline,
            );
        }
    }
    draw_text_layout_into(
        scene,
        tcx,
        &layout,
        Affine::IDENTITY,
        text_transform,
        device_scale,
    );
}

/// Declaration shared by host-native measurement, painting and selection.
pub fn node_paragraph_request(
    tcx: &TextContext,
    node: &PlacedNode,
) -> Option<Arc<crate::paragraph::ParagraphRequest>> {
    let width = (node.paint.wrap_text || node.paint.text_ellipsis || node.paint.text_max_lines > 0)
        .then_some(node.content_size[0].max(0.));
    Some(Arc::new(tcx.paragraph_request(&node.paint, width)?))
}

/// Ordinary text geometry from the selected backend.
pub fn layout_node_paragraph(
    tcx: &mut TextContext,
    node: &PlacedNode,
) -> Option<crate::paragraph::ParagraphLayout> {
    if tcx.uses_native_paragraph(&node.paint) {
        let request = node_paragraph_request(tcx, node)?;
        Some(crate::paragraph::ParagraphLayout::Native(
            tcx.native_paragraph(request)?,
        ))
    } else {
        Some(crate::paragraph::ParagraphLayout::Parley(layout_node_text(
            tcx, node,
        )?))
    }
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
    draw_outline_text(
        scene,
        tcx,
        layout,
        destination_to_output.inverse() * text_to_output,
        device_scale,
    );
}

/// Build a Parley layout for Vello or an explicit glyph-run consumer.
/// Host-native ordinary text uses [`layout_node_paragraph`] instead.
pub fn layout_node_text(
    tcx: &mut TextContext,
    node: &PlacedNode,
) -> Option<Arc<parley::Layout<[u8; 4]>>> {
    let text = node.paint.text.as_ref()?;
    let tabular = node.paint.flags.contains(PaintFlags::TABULAR_NUMS);
    Some(tcx.with_tabular_nums(tabular, |tcx| {
        if node.paint.text_max_lines > 0 {
            crate::text::layout_text_styled_clamped(
                tcx,
                text.clone(),
                node.paint.font_size,
                node.paint.font_weight,
                node.paint.font_italic,
                node.paint.letter_spacing,
                node.paint.line_height,
                node.paint.text_align,
                crate::text::brush_for_color(node.paint.text_color),
                node.paint.text_runs.clone(),
                node.paint.font_family.as_ref(),
                (node.paint.wrap_text || node.paint.text_ellipsis || node.paint.text_max_lines > 0)
                    .then_some(node.content_size[0].max(0.0)),
                node.paint.text_max_lines,
                !node.paint.text_clip_lines,
            )
        } else {
            crate::text::layout_text_styled_overflow(
                tcx,
                text.clone(),
                node.paint.font_size,
                node.paint.font_weight,
                node.paint.font_italic,
                node.paint.letter_spacing,
                node.paint.line_height,
                node.paint.text_align,
                crate::text::brush_for_color(node.paint.text_color),
                node.paint.text_runs.clone(),
                node.paint.font_family.as_ref(),
                (node.paint.wrap_text || node.paint.text_ellipsis)
                    .then_some(node.content_size[0].max(0.0)),
                node.paint.text_ellipsis,
            )
        }
    }))
}

fn draw_underline(
    scene: &mut Scene,
    node: &PlacedNode,
    transform: Affine,
    start: f32,
    end: f32,
    baseline: f32,
) {
    let x0 = start.max(0.);
    let x1 = end.min(node.content_size[0]);
    if x1 <= x0 {
        return;
    }
    let y = baseline + node.paint.font_size * 0.07;
    let rect = Rect::new(
        f64::from(x0),
        f64::from(y),
        f64::from(x1),
        f64::from(y + (node.paint.font_size * 0.05).max(1.)),
    );
    scene.fill(Fill::NonZero, transform, node.paint.text_color, None, &rect);
}

fn draw_outline_text(
    scene: &mut Scene,
    tcx: &mut TextContext,
    layout: &Arc<parley::Layout<[u8; 4]>>,
    text_transform: Affine,
    device_scale: f64,
) {
    let transform = text_transform * Affine::scale(device_scale.recip());
    let glyphs = tcx.native_weight_glyph_scene_scaled(layout, device_scale);
    scene.append_scene((*glyphs).clone(), transform);
}

/// Replay the prior application scene into a GPU-filtered layer, then clip its
/// result to the glass panel. Foreground commands are recorded afterwards.
/// This prototype trades replay work for a backend-neutral command stream;
/// it does not claim a persistent blurred-texture cache.
fn draw_backdrop(scene: &mut Scene, node: &PlacedNode, transform: Affine, device_scale: f64) {
    let sigma = node.paint.backdrop_blur;
    if !sigma.is_finite() || sigma <= 0. || scene.commands.is_empty() {
        return;
    }
    let mut background = scene.clone();
    // Complete the snapshot without closing the live scene. Current-node
    // layers are not the whole story: ancestor opacity and clips are still
    // open in the command stream and must be balanced in the cloned replay.
    let open_layers = scene.commands.iter().fold(0usize, |depth, command| {
        use crate::PaintCommand;
        match command {
            PaintCommand::PushLayer { .. } | PaintCommand::PushClip { .. } => depth + 1,
            PaintCommand::PopLayer => depth.saturating_sub(1),
            _ => depth,
        }
    });
    for _ in 0..open_layers {
        background.pop_layer();
    }
    let [x0, y0, x1, y1] = node.rect.map(f64::from);
    let clip = corner_shape(
        snap_box(Rect::new(x0, y0, x1, y1), device_scale),
        node.paint.border_radii,
        node.paint.corner_smoothing,
    );
    scene.push_layer(BlendMode::default(), 1., transform, &clip, None);
    let filter = crate::filter::GaussianBlur {
        sigma: sigma.min(64.),
        edge: crate::filter::BlurEdge::Transparent,
    };
    // Filter only the card's own extent: the output is confined by the outer
    // rounded clip anyway, so a viewport-wide filter layer would blur the whole
    // frame at vsync cost for a panel-sized result.
    scene.push_layer(BlendMode::default(), 1., transform, &clip, Some(filter));
    scene.append_scene(background, Affine::IDENTITY);
    scene.pop_layer();
    scene.pop_layer();
}

/// Paint `nodes` into `scene` over a `base_color` background. Text nodes are
/// use the host-selected paragraph engine.
pub fn build_scene(
    scene: &mut Scene,
    nodes: &[PlacedNode],
    tcx: &mut TextContext,
    width: u32,
    height: u32,
    base_color: Color,
) {
    build_scene_scaled(scene, nodes, tcx, width, height, base_color, 1.0);
}

/// Build a logical-pixel scene and transform it to physical pixels at encode
/// time. Layout, hit testing and font sizes stay in CSS-like logical units.
pub fn build_scene_scaled(
    scene: &mut Scene,
    nodes: &[PlacedNode],
    tcx: &mut TextContext,
    width: u32,
    height: u32,
    base_color: Color,
    device_scale: f64,
) {
    build_scene_scaled_layers(
        scene,
        &[nodes],
        tcx,
        width,
        height,
        base_color,
        device_scale,
    );
}

/// Encode independent paint-ordered root layers without concatenating their node lists.
pub fn build_scene_scaled_layers(
    scene: &mut Scene,
    roots: &[&[PlacedNode]],
    tcx: &mut TextContext,
    width: u32,
    height: u32,
    base_color: Color,
    device_scale: f64,
) {
    build_scene_scaled_layers_impl(
        scene,
        roots,
        tcx,
        width as f32,
        height as f32,
        base_color,
        device_scale,
        false,
        None,
    );
}

/// Encode layers whose [`PlacedNode`] presentation fields were refreshed by
/// the host. This keeps hit testing and painting on one composed transform.
#[doc(hidden)]
pub fn build_presented_scene_scaled_layers(
    scene: &mut Scene,
    roots: &[&[PlacedNode]],
    tcx: &mut TextContext,
    width: u32,
    height: u32,
    base_color: Color,
    device_scale: f64,
) {
    let mut scratch = SceneScratch::default();
    build_presented_scene_scaled_layers_with_scratch(
        scene,
        roots,
        tcx,
        width as f32,
        height as f32,
        base_color,
        device_scale,
        &mut scratch,
    );
}

/// Encode host-resolved layers while reusing subtree-culling scratch storage.
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn build_presented_scene_scaled_layers_with_scratch(
    scene: &mut Scene,
    roots: &[&[PlacedNode]],
    tcx: &mut TextContext,
    width: impl Into<f64>,
    height: impl Into<f64>,
    base_color: Color,
    device_scale: f64,
    scratch: &mut SceneScratch,
) {
    build_scene_scaled_layers_impl(
        scene,
        roots,
        tcx,
        width.into() as f32,
        height.into() as f32,
        base_color,
        device_scale,
        true,
        Some(scratch),
    );
}

/// A matched subtree lifted out of its original clips for one presentation.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct PresentedFlight {
    pub start: usize,
    pub end: usize,
    pub layer_end: usize,
    pub clip: [f32; 4],
    pub raster_correction: f64,
    pub text_phase: [f64; 2],
}

/// Update only dirty paint fragments. The host supplies dirty IDs including
/// their ancestors, or requests a reset if the preorder changed.
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn patch_presented_scene(
    scene: &mut Scene,
    nodes: &[PlacedNode],
    overlays: &[PlacedNode],
    tcx: &mut TextContext,
    size: (impl Into<f64>, impl Into<f64>),
    base_color: Color,
    scale: f64,
    parts: &mut SceneParts,
    scratch: &mut SceneScratch,
    dirty: Option<&HashSet<NodeId>>,
    flights: &[PresentedFlight],
) {
    if parts.hosted_runs.take().is_some() {
        parts.viewport = None;
    }
    patch_scene(
        scene,
        nodes,
        overlays,
        tcx,
        (size.0.into() as f32, size.1.into() as f32),
        base_color,
        scale,
        parts,
        Some(scratch),
        dirty.map(|ids| ids.iter().copied()),
        |_, id| id,
        flights,
    );
}

/// Re-encode a hosted widget's paint and its ancestors with the ordinary
/// logical transforms used by `build_scene_scaled`.
/// Reuse `parts` while the slot placement and its surrounding nodes are
/// stable. Pass dirty placement indices, including their ancestors, when
/// paint changes. Reset the cache when the ordering changes.
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn patch_hosted_scene(
    scene: &mut Scene,
    nodes: &[PlacedNode],
    tcx: &mut TextContext,
    size: (u32, u32),
    base_color: Color,
    scale: f64,
    parts: &mut SceneParts,
    slot: usize,
    dirty: impl Iterator<Item = usize>,
) {
    if parts
        .hosted_runs
        .as_ref()
        .is_none_or(|runs| runs.slot != slot)
    {
        let scroll_roots: HashSet<_> = parts.scroll_roots.iter().copied().collect();
        let scrollports = nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| scroll_roots.contains(&node.node_id))
            .map(|(index, _)| index);
        parts.hosted_runs = Some(hosted_runs::HostedSiblingRuns::new(
            nodes,
            slot,
            scrollports,
        ));
        parts.viewport = None;
    }
    patch_scene(
        scene,
        nodes,
        &[],
        tcx,
        (size.0 as f32, size.1 as f32),
        base_color,
        scale,
        parts,
        None,
        Some(dirty),
        |parts, index| {
            let owner = parts.hosted_runs.as_ref().unwrap().owner(index);
            nodes[owner].node_id
        },
        &[],
    );
}

#[allow(clippy::too_many_arguments)]
fn patch_scene<T>(
    scene: &mut Scene,
    nodes: &[PlacedNode],
    overlays: &[PlacedNode],
    tcx: &mut TextContext,
    size: (f32, f32),
    base_color: Color,
    scale: f64,
    parts: &mut SceneParts,
    scratch: Option<&mut SceneScratch>,
    dirty: Option<impl Iterator<Item = T>>,
    dirty_node: impl Fn(&SceneParts, T) -> NodeId,
    flights: &[PresentedFlight],
) {
    let viewport = (size.0.to_bits(), size.1.to_bits(), scale.to_bits());
    let dirty = dirty.filter(|_| parts.viewport == Some(viewport));
    if let Some(dirty) = dirty {
        for entry in dirty {
            let id = dirty_node(parts, entry);
            if let Some(owner) = parts.leaf_run_owners.get(&id) {
                parts.by_node.remove(owner);
            }
            parts.by_node.remove(&id);
        }
    } else {
        parts.by_node.clear();
        parts.leaf_run_owners.clear();
    }
    parts.viewport = Some(viewport);
    parts.rebuilt = 0;
    parts.reused = 0;

    let device = Affine::scale(scale);
    let bg = Rect::new(0., 0., size.0 as f64, size.1 as f64);
    scene.reset();
    if base_color != Color::TRANSPARENT {
        scene.fill(Fill::NonZero, device, base_color, None, &bg);
    }
    let openings = HashMap::new();
    let (openings, text_raster) = if let Some(scratch) = scratch {
        scratch.text_raster.begin_frame();
        (
            &scratch.embedded_view_openings,
            Some(&mut scratch.text_raster),
        )
    } else {
        (&openings, None)
    };
    let mut encoder = Encoder {
        tcx,
        device,
        bg,
        viewport: bg,
        device_scale: scale,
        use_presentations: text_raster.is_some(),
        parts: Some(parts),
        flights,
        text_raster,
        openings,
    };
    encoder.encode_nodes::<false>(scene, nodes, &[], Affine::IDENTITY, bg, TextRaster::RESTING);
    encoder.encode_flights_at(scene, nodes, nodes.len());
    if encoder.use_presentations
        && encoder
            .parts
            .as_ref()
            .is_some_and(|parts| parts.scroll_roots.len() > 1)
    {
        // The GPU scroll-copy hint describes a single translated body.
        scene.scroll_paint = None;
    }
    let saved_parts = encoder.parts.take();
    encoder.flights = &[];
    encoder.encode_nodes::<false>(
        scene,
        overlays,
        &[],
        Affine::IDENTITY,
        bg,
        TextRaster::RESTING,
    );
    // A reused fragment did not visit its children, but their last scale
    // still determines the raster density when they next change.
    if let (Some(text), Some(parts)) = (encoder.text_raster, saved_parts) {
        text.scales.retain(|id, (last, _)| {
            *last == text.frame
                || parts.by_node.contains_key(id)
                || parts.leaf_run_owners.contains_key(id)
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn build_scene_scaled_layers_impl(
    scene: &mut Scene,
    roots: &[&[PlacedNode]],
    tcx: &mut TextContext,
    width: f32,
    height: f32,
    base_color: Color,
    device_scale: f64,
    use_presentations: bool,
    scratch: Option<&mut SceneScratch>,
) {
    scene.reset();
    let device = Affine::scale(device_scale);
    let bg = Rect::new(0.0, 0.0, width as f64, height as f64);
    if base_color != Color::TRANSPARENT {
        scene.fill(Fill::NonZero, device, base_color, None, &bg);
    }
    let mut local_scratch = SceneScratch::default();
    let scratch = scratch.unwrap_or(&mut local_scratch);
    scratch.text_raster.begin_frame();
    let mut encoder = Encoder {
        tcx,
        device,
        bg,
        viewport: bg,
        device_scale,
        use_presentations,
        parts: None,
        flights: &[],
        text_raster: use_presentations.then_some(&mut scratch.text_raster),
        openings: &scratch.embedded_view_openings,
    };
    for nodes in roots {
        let subtree_ink = (use_presentations && should_prepare_subtree_ink(nodes, bg)).then(|| {
            prepare_subtree_ink(nodes, &mut scratch.subtree_ink, &mut scratch.subtree_stack);
            scratch.subtree_ink.as_slice()
        });
        if let Some(subtree_ink) = subtree_ink {
            encoder.encode_nodes::<true>(
                scene,
                nodes,
                subtree_ink,
                Affine::IDENTITY,
                bg,
                TextRaster::RESTING,
            );
        } else {
            // Keep the common all-visible and small-scene path monomorphized
            // without one optional-ink branch per node.
            encoder.encode_nodes::<false>(
                scene,
                nodes,
                &[],
                Affine::IDENTITY,
                bg,
                TextRaster::RESTING,
            );
        }
    }
    scratch.text_raster.finish_frame();
}

struct Encoder<'a> {
    tcx: &'a mut TextContext,
    device: Affine,
    bg: Rect,
    viewport: Rect,
    device_scale: f64,
    use_presentations: bool,
    parts: Option<&'a mut SceneParts>,
    flights: &'a [PresentedFlight],
    text_raster: Option<&'a mut TextRasterWatch>,
    openings: &'a HashMap<NodeId, EmbeddedViewOpening>,
}

#[derive(Clone, Copy)]
struct NodeBatch<'a> {
    nodes: &'a [PlacedNode],
    subtree_ink: &'a [SubtreeInk],
}

/// Use preorder-aligned runs so invalidating a member never affects an
/// overlapping cached run. Only leaves under the same parent can share one.
fn leaf_run_end(nodes: &[PlacedNode], start: usize) -> Option<usize> {
    const LEAVES_PER_RUN: usize = 64;
    if !start.is_multiple_of(LEAVES_PER_RUN) {
        return None;
    }
    let end = start + LEAVES_PER_RUN;
    let siblings = nodes.get(start..end)?;
    let first = &siblings[0];
    let last = &siblings[LEAVES_PER_RUN - 1];
    if first.depth != last.depth
        || first.parent_node_id != last.parent_node_id
        || nodes.get(end).is_some_and(|next| next.depth > first.depth)
    {
        return None;
    }
    siblings
        .iter()
        .all(|node| {
            node.depth == first.depth
                && node.parent_node_id == first.parent_node_id
                && node.world_opacity > 0.
                && node.paint.flags.joined_edge().is_none()
        })
        .then_some(end)
}

impl Encoder<'_> {
    fn encode_nodes<const SUBTREE_CULL: bool>(
        &mut self,
        scene: &mut Scene,
        nodes: &[PlacedNode],
        subtree_ink: &[SubtreeInk],
        parent_transform: Affine,
        inherited_clip: Rect,
        inherited_text: TextRaster,
    ) {
        let batch = NodeBatch { nodes, subtree_ink };
        let mut cursor = 0;
        while cursor < nodes.len() {
            self.encode_subtree::<SUBTREE_CULL>(
                scene,
                batch,
                &mut cursor,
                parent_transform,
                inherited_clip,
                inherited_text,
            );
        }
    }

    fn encode_flights_at(&mut self, scene: &mut Scene, nodes: &[PlacedNode], layer_end: usize) {
        for flight in self
            .flights
            .iter()
            .filter(|flight| flight.layer_end == layer_end)
        {
            let [left, top, right, bottom] = flight.clip.map(f64::from);
            let clip = Rect::new(left, top, right, bottom).intersect(self.viewport);
            if clip.is_zero_area() {
                continue;
            }
            scene.push_clip_layer(self.device, &clip);
            let mut cursor = flight.start;
            self.encode_subtree_inner::<false>(
                scene,
                NodeBatch {
                    nodes,
                    subtree_ink: &[],
                },
                &mut cursor,
                Affine::IDENTITY,
                clip,
                TextRaster {
                    factor: flight.raster_correction,
                    phase: flight.text_phase,
                },
            );
            let root = &nodes[flight.start];
            if root.paint.flags.joined_edge().is_some()
                && paints_viewport(root, root.world_transform, clip)
            {
                draw_joined_outline(
                    scene,
                    root,
                    self.device * root.world_transform,
                    self.device_scale,
                );
            }
            scene.pop_layer();
        }
    }

    /// Encode one preorder subtree and leave `cursor` at its next sibling.
    ///
    /// The old slice-based walk searched forward for the end of every
    /// subtree before recursively doing the same work again. A deep tree
    /// therefore revisited the tail at every level. The cursor consumes each
    /// entry once, matching the single DFS used by MyGO's linked node tree.
    fn encode_subtree<const SUBTREE_CULL: bool>(
        &mut self,
        scene: &mut Scene,
        batch: NodeBatch<'_>,
        cursor: &mut usize,
        parent_transform: Affine,
        inherited_clip: Rect,
        inherited_text: TextRaster,
    ) {
        if let Ok(i) = self
            .flights
            .binary_search_by_key(cursor, |flight| flight.start)
        {
            *cursor = self.flights[i].end;
            return;
        }
        if let Some(parts) = self.parts.as_ref() {
            let id = batch.nodes[*cursor].node_id;
            let moving_port = parts.scroll_roots.contains(&id);
            if moving_port || parts.scroll_ancestors.contains(&id) {
                // Ancestors are emitted directly but can still reuse their
                // other children. The port keeps its flat scroll-copy span.
                let saved = if moving_port { self.parts.take() } else { None };
                self.encode_subtree_inner::<SUBTREE_CULL>(
                    scene,
                    batch,
                    cursor,
                    parent_transform,
                    inherited_clip,
                    inherited_text,
                );
                if moving_port {
                    self.parts = saved;
                }
                return;
            }
        }
        if let Some(parts) = self.parts.as_mut() {
            let start = *cursor;
            let n = &batch.nodes[start];
            let id = n.node_id;
            let transform = n.world_transform;
            let world_opacity = n.world_opacity;
            if let Some(part) = parts.by_node.get(&id)
                && part.clip == inherited_clip
                && part.transform == transform
                && part.world_opacity == world_opacity
                && part.inherited_text == inherited_text
                && part.run_parent_transform.is_none_or(|previous| {
                    self.flights.is_empty() && previous == parent_transform
                })
                // Settling is paint work even without a geometry change.
                && !part.text_needs_frame
            {
                *cursor = part.end;
                scene.append_cached_scene(part.scene.clone(), Affine::IDENTITY);
                parts.reused += 1;
                return;
            }

            let mut fragment = Scene::new();
            let bucketed = self.text_raster.as_ref().map_or(0, |text| text.bucketed);
            let hosted_run = parts.hosted_runs.as_ref().and_then(|runs| runs.end(start));
            let leaf_run =
                (parts.hosted_runs.is_none() && !SUBTREE_CULL && self.flights.is_empty())
                    .then(|| leaf_run_end(batch.nodes, start))
                    .flatten();
            // Hosted runs contain only static siblings. Store their commands
            // directly in the run instead of retaining each descendant too.
            let saved_parts = hosted_run.and_then(|_| self.parts.take());
            loop {
                self.encode_subtree_inner::<SUBTREE_CULL>(
                    &mut fragment,
                    batch,
                    cursor,
                    parent_transform,
                    inherited_clip,
                    inherited_text,
                );
                if hosted_run.or(leaf_run).is_none_or(|end| *cursor >= end) {
                    break;
                }
            }
            if saved_parts.is_some() {
                self.parts = saved_parts;
            }
            let parts = self.parts.as_mut().unwrap();
            if let Some(end) = leaf_run {
                for member in &batch.nodes[start + 1..end] {
                    parts.by_node.remove(&member.node_id);
                    parts.leaf_run_owners.insert(member.node_id, id);
                }
            }
            parts.by_node.insert(
                id,
                ScenePart {
                    scene: fragment.clone(),
                    end: *cursor,
                    clip: inherited_clip,
                    transform,
                    world_opacity,
                    inherited_text,
                    run_parent_transform: hosted_run.or(leaf_run).map(|_| parent_transform),
                    text_needs_frame: self
                        .text_raster
                        .as_ref()
                        .is_some_and(|text| text.bucketed != bucketed),
                },
            );
            parts.rebuilt += 1;
            scene.append_cached_scene(fragment, Affine::IDENTITY);
        } else {
            self.encode_subtree_inner::<SUBTREE_CULL>(
                scene,
                batch,
                cursor,
                parent_transform,
                inherited_clip,
                inherited_text,
            );
        }
    }

    fn encode_subtree_inner<const SUBTREE_CULL: bool>(
        &mut self,
        scene: &mut Scene,
        batch: NodeBatch<'_>,
        cursor: &mut usize,
        parent_transform: Affine,
        inherited_clip: Rect,
        inherited_text: TextRaster,
    ) {
        let index = *cursor;
        if SUBTREE_CULL {
            let ink = batch.subtree_ink[index];
            if ink.cullable && (!ink.has_ink || !rect_intersects(ink.ink, inherited_clip)) {
                *cursor = ink.end;
                return;
            }
        }
        let n = &batch.nodes[index];
        let depth = n.depth;
        let opacity = n.paint.opacity * n.paint.motion_opacity.unwrap_or(1.0).clamp(0.0, 1.0);
        if opacity <= 0.0 || inherited_clip.width() <= 0.0 || inherited_clip.height() <= 0.0 {
            *cursor += 1;
            while *cursor < batch.nodes.len() && batch.nodes[*cursor].depth > depth {
                if depth == 0 && !self.flights.is_empty() {
                    self.encode_flights_at(scene, batch.nodes, *cursor);
                }
                *cursor += 1;
            }
            return;
        }
        let has_rounded_corners = n.paint.border_radii.max() > 0.0;
        let css_transform = if self.use_presentations {
            n.world_transform
        } else {
            resolve_node_transform(n, parent_transform)
        };
        let node_transform = self.device * css_transform;
        // MyGO ui/transition.go (MIT, f8f8a8df): only translated text
        // retains its resting phase. A scaled or rotated subtree rasters
        // with the transform it actually presents.
        let [a, b, c, d, _, _] = css_transform.as_coeffs();
        let text_phase = if [a, b, c, d] == [1., 0., 0., 1.] {
            let mut phase = inherited_text.phase;
            if let MotionTransform::RestingTranslation(rest) = n.paint.motion_transform {
                let current = n.paint.runtime_transform.map_or([0.; 2], |m| [m[4], m[5]]);
                for axis in 0..2 {
                    phase[axis] += f64::from(current[axis]) - f64::from(rest[axis]);
                }
            }
            phase
        } else {
            [0.; 2]
        };
        let raster_factor = inherited_text.factor
            * f64::from(if n.paint.raster_scale_correction > 0. {
                n.paint.raster_scale_correction
            } else {
                1.
            });
        let paints_node = if SUBTREE_CULL {
            let ink = batch.subtree_ink[index];
            !ink.own_cullable || (ink.has_ink && rect_intersects(ink.own, inherited_clip))
        } else {
            paints_viewport(n, css_transform, inherited_clip)
        };
        let child_clip = n
            .own_clip
            .and_then(|clip| clip_bounds(clip, css_transform))
            .map_or(inherited_clip, |clip| inherited_clip.intersect(clip));
        let raster_density = if paints_node
            && n.paint.text.is_some()
            && raster_factor == 1.
            && a.is_finite()
            && d.is_finite()
            && a > 0.
            && d > 0.
            && b == 0.
            && c == 0.
            && self.tcx.uses_native_paragraph(&n.paint)
        {
            self.text_raster.as_mut().and_then(|watch| {
                watch.density(
                    n.node_id,
                    [a, d],
                    self.device_scale,
                    f64::from(n.paint.font_size),
                    opacity < 1.,
                )
            })
        } else {
            None
        };
        let enc = EncodeCtx {
            node: n,
            node_transform,
            paints_node,
            has_rounded_corners,
            device: self.device,
            bg: &self.bg,
            viewport: self.viewport,
            device_scale: self.device_scale,
            raster_factor,
            text_phase,
            raster_density,
            opening: (!self.openings.is_empty())
                .then(|| self.openings.get(&n.node_id))
                .flatten(),
        };
        let mut layers = encode_node(scene, self.tcx, &enc);
        let scroll_clip = (layers == 1
            && self.parts.is_none()
            && n.own_clip.is_some()
            && n.scroll.scrollable.contains(&true)
            && n.scroll.range.iter().any(|&range| range > 0.)
            && css_transform == Affine::IDENTITY
            && matches!(
                scene.commands.last(),
                Some(crate::PaintCommand::PushClip { .. })
            ))
        .then(|| scene.commands.len() - 1);
        let mut joined_outlines = Vec::new();
        *cursor += 1;
        while *cursor < batch.nodes.len() && batch.nodes[*cursor].depth > depth {
            let child = &batch.nodes[*cursor];
            if child.paint.flags.joined_edge().is_some()
                && child.paint.outline_width > 0.
                && child.paint.outline_color.is_some()
                && child.paint.opacity > 0.
                && self
                    .flights
                    .binary_search_by_key(cursor, |flight| flight.start)
                    .is_err()
            {
                joined_outlines.push(child);
            }
            self.encode_subtree::<SUBTREE_CULL>(
                scene,
                batch,
                cursor,
                css_transform,
                child_clip,
                TextRaster {
                    factor: raster_factor,
                    phase: text_phase,
                },
            );
        }
        // The scrollbar lives inside the node's border box, so the node's
        // existing visibility result also covers it. Most nodes have no live
        // overlay scrollbar; do not recompute visual bounds and transform
        // them a second time for those nodes.
        let overlay = scene.commands.len();
        let horizontal_overlay = if paints_node && n.scroll.opacity > 0.0 {
            draw_scrollbars(scene, n, node_transform, self.device_scale)
        } else {
            overlay
        };
        if let Some(clip) = scroll_clip.filter(|_| joined_outlines.is_empty()) {
            scene.scroll_paint = Some(crate::paint::ScrollPaint {
                clip,
                overlay,
                horizontal_overlay,
                close: scene.commands.len(),
                offset: n
                    .scroll
                    .offset
                    .map(|offset| -f64::from(offset) * self.device_scale),
            });
        }
        if !joined_outlines.is_empty() {
            // The own clip is the innermost persistent layer. Keep this
            // group's opacity/filter and all ancestor clips in effect.
            if n.own_clip.is_some() {
                scene.pop_layer();
                layers -= 1;
            }
            for child in joined_outlines {
                let transform = if self.use_presentations {
                    child.world_transform
                } else {
                    resolve_node_transform(child, css_transform)
                };
                if paints_viewport(child, transform, inherited_clip) {
                    draw_joined_outline(scene, child, self.device * transform, self.device_scale);
                }
            }
        }
        for _ in 0..layers {
            scene.pop_layer();
        }
    }
}

/// Per-node inputs resolved by the full scene traversal.
struct EncodeCtx<'a> {
    node: &'a PlacedNode,
    node_transform: Affine,
    paints_node: bool,
    has_rounded_corners: bool,
    device: Affine,
    bg: &'a Rect,
    viewport: Rect,
    device_scale: f64,
    raster_factor: f64,
    text_phase: [f64; 2],
    raster_density: Option<f64>,
    opening: Option<&'a EmbeddedViewOpening>,
}
fn encode_node(scene: &mut Scene, tcx: &mut TextContext, enc: &EncodeCtx<'_>) -> usize {
    let EncodeCtx {
        node: n,
        node_transform,
        paints_node,
        has_rounded_corners,
        device,
        bg,
        viewport,
        device_scale,
        ..
    } = enc;
    let n: &PlacedNode = n;
    let device = *device;
    let bg = *bg;
    let viewport = *viewport;
    let device_scale = *device_scale;
    let paints_node = *paints_node;
    let has_rounded_corners = *has_rounded_corners;
    let mut layers = 0;

    // Keep ancestor transform, opacity, and clip state even when this
    // node's own visual bounds are offscreen: a transformed descendant can
    // still enter the viewport. Only node-owned paint is culled here.
    let opacity = n.paint.opacity * n.paint.motion_opacity.unwrap_or(1.0).clamp(0.0, 1.0);
    let sigma = n.paint.foreground_blur;
    if sigma.is_finite() && sigma > 0. {
        let filter = crate::filter::GaussianBlur {
            sigma: sigma.min(64.),
            edge: crate::filter::BlurEdge::Transparent,
        };
        // Filtering and opacity share one isolated layer. Expanded bounds keep
        // the halo outside the source box instead of clipping it at the glyph edge.
        scene.push_layer(
            BlendMode::default(),
            opacity,
            *node_transform,
            &visual_bounds(n),
            Some(filter),
        );
        layers += 1;
    } else if opacity < 1.0 {
        scene.push_layer(BlendMode::default(), opacity, device, &bg, None);
        layers += 1;
    }

    if paints_node {
        draw_backdrop(scene, n, *node_transform, device_scale);
        draw_node_box(scene, n, *node_transform, device_scale);
    }

    if let Some([cx0, cy0, cx1, cy1]) = n.own_clip {
        let extent = viewport.width().max(viewport.height()) * 4.0 + 4096.0;
        let finite = |value: f32| {
            if value == f32::NEG_INFINITY {
                -extent
            } else if value == f32::INFINITY {
                extent
            } else {
                f64::from(value)
            }
        };
        // Keep the scissor contour on the same physical edges as the painted
        // box. Otherwise a snapped one-pixel border can still be softened by
        // an adjacent fractional clip edge.
        let clip_rect = snap_box(
            Rect::new(finite(cx0), finite(cy0), finite(cx1), finite(cy1)),
            device_scale,
        );
        push_node_clip(
            scene,
            clip_rect,
            n.own_clip_radii,
            n.paint.corner_smoothing,
            *node_transform,
            device_scale,
        );
        layers += 1;
    }

    if let Some(opening) = enc.opening {
        let [x0, y0, x1, y1] = opening.frame;
        let [width, height] = opening.layout_size;
        let [top_left, top_right, bottom_right, bottom_left] = opening.radii.map(|r| r as f32);
        let shape = corner_shape(
            Rect::new(0., 0., width, height),
            CornerRadii {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            },
            n.paint.corner_smoothing,
        );
        scene.erase(
            device
                * Affine::translate((x0, y0))
                * Affine::scale_non_uniform((x1 - x0) / width, (y1 - y0) / height),
            &shape,
            1.,
        );
    }

    if paints_node {
        draw_picture(scene, n, *node_transform, device_scale);
        draw_vector_path(scene, n, *node_transform);
    }

    if paints_node && let Some(ws) = &n.paint.widget {
        // Keep rounded widget clipping inside the fragment itself. Some
        // GPU backends do not reliably carry a parent clip across an
        // appended scene at HiDPI; local encoding also avoids mixing
        // absolute logical and fragment coordinates.
        let outer_widget_clip = (!has_rounded_corners || n.paint.corner_smoothing > 0.)
            .then(|| widget_clip(n))
            .flatten();
        if let Some(([cx0, cy0, cx1, cy1], radii)) = outer_widget_clip {
            let widget_clip = snap_box(
                Rect::new(
                    cx0.max(0.0) as f64,
                    cy0.max(0.0) as f64,
                    cx1.min(viewport.width() as f32) as f64,
                    cy1.min(viewport.height() as f32) as f64,
                ),
                device_scale,
            );
            scene.push_clip_layer(
                *node_transform,
                &corner_shape(widget_clip, radii, n.paint.corner_smoothing),
            );
        }
        scene.append_cached_scene(
            (**ws).clone(),
            *node_transform
                * Affine::translate((n.content_origin[0] as f64, n.content_origin[1] as f64)),
        );
        if outer_widget_clip.is_some() {
            scene.pop_layer();
        }
    }

    if paints_node {
        draw_text_at_raster_scale(scene, tcx, enc);
    }
    layers
}

#[cfg(test)]
mod tests {
    #[test]
    fn box_clip_retains_continuous_geometry_and_the_original_fallback_path() {
        use super::{Affine, CornerRadii, Rect, Scene, corner_shape};
        use crate::PaintCommand;

        let rect = Rect::new(15.25, 8.5, 215.25, 408.5);
        let radii = CornerRadii::uniform(8.);
        let transform = Affine::scale(2.);
        let mut scene = Scene::new();
        scene.push_box_clip(transform, rect, radii, 1.);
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

    #[test]
    fn editing_shared_widget_commands_discards_only_the_edited_ink_bounds() {
        let bounds = super::Rect::new(-5., 0., 10., 20.);
        let original = super::Scene::new().with_local_ink_bounds(bounds);
        let mut edited = original.clone();
        edited.commands.push(crate::PaintCommand::PopLayer);
        assert_eq!(edited.local_ink_bounds(), None);
        assert_eq!(original.local_ink_bounds(), Some(bounds));
    }

    #[test]
    fn text_raster_watches_reuse_a_bucket_then_restore_exact_density() {
        let node = taffy::NodeId::from(1_u64);
        let mut text = super::TextRasterWatch::default();
        let mut sample = |scale| {
            text.begin_frame();
            let density = text.density(node, scale, 2., 16., false);
            text.finish_frame();
            (density, text.bucketed != 0)
        };
        assert_eq!(sample([1., 1.]), (None, false));
        let (a, settling) = sample([1.11, 1.14]);
        assert!(settling);
        let (b, _) = sample([1.12, 1.16]);
        assert_eq!(a, b);
        assert!(a.unwrap() >= 1.16 * 2.);
        assert_eq!(sample([1.12, 1.16]), (None, false));
        text.begin_frame();
        text.finish_frame();
        assert!(text.scales.is_empty());
    }

    #[test]
    fn text_revealed_during_scaling_uses_a_bucket_on_its_first_visible_frame() {
        let node = NodeId::from(1_u64);
        let mut text = TextRasterWatch::default();
        text.begin_frame();
        let density = text.density(node, [1.12, 1.12], 2., 16., true).unwrap();
        assert!(density >= 2.24);
        assert_eq!(text.bucketed, 1);
        text.finish_frame();

        text.begin_frame();
        assert_eq!(text.density(node, [1.12, 1.12], 2., 16., true), None);
        assert_eq!(text.bucketed, 0);
    }

    use super::*;
    use crate::style::Shadow;

    #[test]
    fn joined_outline_is_above_its_siblings_and_outside_the_shared_clip() {
        let mut parent = test_node(0, [20., 20., 81., 45.]);
        parent.own_clip = Some(parent.rect);
        parent.paint.opacity = 0.5;
        let mut leading = test_node(1, [21., 21., 50., 44.]);
        leading.paint.background = None;
        leading.paint.border_radii = CornerRadii::outside(7., false);
        leading.paint.flags = leading
            .paint
            .flags
            .with_joined_edge(Some(plico::JoinedEdge::BorderedLeft));
        leading.paint.outline_width = 2.;
        leading.paint.outline_offset = 1.;
        let focus = Color::from_rgb8(0, 0, 255);
        leading.paint.outline_color = Some(focus);
        let mut trailing = test_node(1, [51., 21., 80., 44.]);
        let sibling = Color::from_rgb8(255, 0, 0);
        trailing.paint.background = Some(sibling);

        let mut scene = Scene::new();
        build_scene(
            &mut scene,
            &[parent, leading, trailing],
            &mut TextContext::new(),
            100,
            80,
            Color::WHITE,
        );
        let fill = |color| {
            scene
                .commands
                .iter()
                .enumerate()
                .find_map(|(index, command)| {
                    let crate::PaintCommand::Fill {
                        brush: peniko::Brush::Solid(ink),
                        shape,
                        ..
                    } = command
                    else {
                        return None;
                    };
                    (*ink == color).then_some((index, shape.bounding_box()))
                })
                .unwrap()
        };
        let (index, bounds) = fill(focus);
        assert!(index > fill(sibling).0);
        assert!((bounds.x0 - 17.).abs() < 0.02);
        assert_eq!([bounds.y0, bounds.x1, bounds.y1], [17., 53., 48.]);
        assert!(matches!(
            scene.commands[index - 1],
            crate::PaintCommand::PopLayer
        ));
        assert!(matches!(
            scene.commands[index + 1],
            crate::PaintCommand::PopLayer
        ));
    }

    #[test]
    fn layout_rounding_does_not_turn_a_uniform_border_into_four_edges() {
        use taffy::prelude::*;

        let mut tree = TaffyTree::new();
        let child = tree
            .new_leaf_with_context(
                Style {
                    position: Position::Absolute,
                    inset: taffy::geometry::Rect {
                        left: length(0.4),
                        top: length(0.4),
                        right: auto(),
                        bottom: auto(),
                    },
                    size: Size {
                        width: length(38.),
                        height: length(38.),
                    },
                    border: taffy::geometry::Rect::length(3.2),
                    ..Default::default()
                },
                Paint {
                    border: Some((3.2, Color::BLACK)),
                    border_radii: CornerRadii::uniform(9.),
                    corner_smoothing: 0.,
                    ..Default::default()
                },
            )
            .unwrap();
        let root = tree.new_with_children(Style::default(), &[child]).unwrap();
        tree.compute_layout(
            root,
            Size {
                width: length(100.),
                height: length(100.),
            },
        )
        .unwrap();
        let mut nodes = Vec::new();
        crate::layout::flatten_with_scroll_into(&tree, root, &Default::default(), &mut nodes);
        let node = &nodes[0];
        assert_ne!(node.border_widths[0], node.border_widths[2]);
        let mut scene = Scene::new();
        draw_node_box(&mut scene, node, Affine::IDENTITY, 1.);
        let [crate::PaintCommand::Stroke { style, shape, .. }] = scene.commands.as_slice() else {
            panic!("a uniform border should use one rounded contour");
        };
        assert_eq!(style.width, 3.);
        assert_eq!(shape.as_rounded_rect().unwrap().radii().top_left, 7.5);
    }

    #[test]
    fn background_gradient_emits_linear_gradient_fill() {
        let mut node = test_node(0, [0., 0., 120., 40.]);
        node.paint.box_decoration = Some(Arc::new(crate::style::BoxDecoration {
            background_gradient: Some((180., Color::WHITE, Color::BLACK)),
            ..Default::default()
        }));
        node.paint.border_radii = CornerRadii {
            top_left: 8.,
            top_right: 0.,
            bottom_right: 0.,
            bottom_left: 8.,
        };

        let mut scene = Scene::new();
        draw_node_box(&mut scene, &node, Affine::IDENTITY, 1.);

        assert!(scene.commands.iter().any(|cmd| matches!(
            cmd,
            crate::PaintCommand::Fill {
                brush: peniko::Brush::Gradient(_),
                ..
            }
        )));
    }

    #[test]
    fn equal_width_border_sides_keep_their_own_colors() {
        let mut node = test_node(0, [0., 0., 120., 40.]);
        node.paint.background = None;
        node.paint.border = Some((2., Color::BLACK));
        let red = Color::from_rgb8(255, 0, 0);
        let blue = Color::from_rgb8(0, 0, 255);
        node.paint.box_decoration = Some(Arc::new(crate::style::BoxDecoration {
            border_edge_colors: Some([Some(red), None, Some(blue), None]),
            ..Default::default()
        }));
        node.paint_border_widths = [2.; 4];

        let mut scene = Scene::new();
        draw_node_box(&mut scene, &node, Affine::IDENTITY, 1.);

        let colors: Vec<_> = scene
            .commands
            .iter()
            .filter_map(|command| match command {
                crate::PaintCommand::Stroke {
                    brush: peniko::Brush::Solid(color),
                    ..
                } => Some(*color),
                _ => None,
            })
            .collect();
        assert_eq!(colors, [red, Color::BLACK, blue, Color::BLACK]);
    }

    #[test]
    fn static_node_boxes_and_continuous_borders_snap_at_fractional_dpi() {
        let mut node = test_node(0, [0.5, 1., 16.5, 17.]);
        node.paint.background = Some(Color::WHITE);
        node.paint.border = Some((1., Color::BLACK));
        node.paint.border_radii = CornerRadii::uniform(4.);
        node.paint.corner_smoothing = 1.;
        node.border_widths = [1.; 4];
        node.paint_border_widths = [1.; 4];

        let mut scene = Scene::new();
        draw_node_box(&mut scene, &node, Affine::scale(1.25), 1.25);

        let crate::PaintCommand::BoxShadow { rect, .. } = scene.commands[0] else {
            panic!("continuous background should use the analytical box path");
        };
        assert_eq!(rect, Rect::new(0.8, 0.8, 16.8, 16.8));
        let crate::PaintCommand::Fill {
            fill: Fill::EvenOdd,
            transform,
            ref shape,
            ..
        } = scene.commands[1]
        else {
            panic!("continuous border should remain an even-odd ring");
        };
        assert_eq!(
            transform.transform_rect_bbox(shape.bounding_box()),
            Rect::new(1., 1., 21., 21.)
        );
        let rect = Rect::new(0., 0., 16., 16.);
        let mut expected = corner_shape(rect, CornerRadii::uniform(4.), 1.).into_bez_path();
        let border_width = f64::from(snap_border_width(1., 1.25));
        expected.extend(
            corner_shape(
                Rect::new(
                    rect.x0 + border_width,
                    rect.y0 + border_width,
                    rect.x1 - border_width,
                    rect.y1 - border_width,
                ),
                CornerRadii::uniform(4.).inset(border_width as f32),
                1.,
            )
            .into_bez_path()
            .elements()
            .iter()
            .copied(),
        );
        assert_eq!(shape.to_path(0.1), expected);
    }

    #[test]
    fn outlines_scrollbars_and_local_highlights_share_physical_pixel_snapping() {
        let assert_rect_near = |actual: Rect, expected: Rect| {
            for (actual, expected) in [
                (actual.x0, expected.x0),
                (actual.y0, expected.y0),
                (actual.x1, expected.x1),
                (actual.y1, expected.y1),
            ] {
                assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
            }
        };
        let mut outlined = test_node(0, [0.5, 1., 16.5, 17.]);
        outlined.paint.background = None;
        outlined.paint.outline_width = 1.;
        outlined.paint.outline_offset = 1.;
        outlined.paint.outline_color = Some(Color::BLACK);
        outlined.paint.border_radii = CornerRadii::uniform(4.);
        outlined.paint.corner_smoothing = 1.;
        let mut scene = Scene::new();
        draw_node_box(&mut scene, &outlined, Affine::scale(1.25), 1.25);
        let crate::PaintCommand::Fill { fill, shape, .. } = &scene.commands[0] else {
            panic!("outline should be an exact filled ring");
        };
        assert_eq!(*fill, Fill::EvenOdd);
        assert_eq!(shape.bounding_box(), Rect::new(-1.6, -1.6, 19.2, 19.2));

        let mut scrolling = test_node(0, [0., 0., 101., 101.]);
        scrolling.paint.background = None;
        scrolling.scroll = crate::layout::ScrollMetrics {
            port: [0.5, 0.5, 100.5, 100.5],
            scrollable: [false, true],
            range: [0., 100.],
            offset: [0., 50.],
            opacity: 1.,
            interaction: 0,
        };
        scene.reset();
        draw_scrollbars(&mut scene, &scrolling, Affine::scale(1.25), 1.25);
        let expected_track = snap_box(
            scrollbar_track(&scrolling, ScrollAxis::Vertical).unwrap(),
            1.25,
        );
        let expected_thumb = snap_box(
            scrollbar_thumb(&scrolling, ScrollAxis::Vertical).unwrap(),
            1.25,
        );
        let crate::PaintCommand::Fill { shape: track, .. } = &scene.commands[0] else {
            panic!("scrollbar track should be filled");
        };
        let crate::PaintCommand::Fill { shape: thumb, .. } = &scene.commands[1] else {
            panic!("scrollbar thumb should be filled");
        };
        assert_rect_near(track.bounding_box(), expected_track);
        assert_rect_near(thumb.bounding_box(), expected_thumb);

        assert_rect_near(
            snap_local_box(Rect::new(0.25, 0.25, 8.25, 5.25), [10.25, 20.25], 1.25),
            Rect::new(0.15, 0.55, 8.15, 5.35),
        );
    }

    #[test]
    fn node_owned_clip_uses_the_same_snapped_edges_as_its_box() {
        let mut node = test_node(0, [0.5, 0.5, 20.5, 20.5]);
        node.paint.background = None;
        node.own_clip = Some([0.5, 0.5, 20.5, 20.5]);
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        build_scene_scaled(
            &mut scene,
            &[node],
            &mut text,
            40,
            40,
            Color::TRANSPARENT,
            1.25,
        );
        let crate::PaintCommand::PushClip { clip, .. } = &scene.commands[0] else {
            panic!("node clip should be encoded");
        };
        assert_eq!(clip.bounding_box(), Rect::new(0.8, 0.8, 20.8, 20.8));
    }

    #[test]
    fn uniform_continuous_fills_are_analytical_without_changing_other_geometry() {
        let mut node = test_node(0, [0., 0., 40., 30.]);
        node.paint.background = Some(Color::WHITE);
        node.paint.border_radii = CornerRadii::uniform(6.);
        node.paint.corner_smoothing = 1.;
        let mut scene = Scene::new();
        draw_node_box(&mut scene, &node, Affine::scale(1.5), 1.5);
        assert!(matches!(
            scene.commands[0],
            crate::PaintCommand::BoxShadow {
                radius: 6.,
                std_dev: 0.,
                corner_smoothing: 1.,
                ..
            }
        ));
        for transform in [Affine::scale_non_uniform(1., 2.), Affine::rotate(0.1)] {
            let mut scene = Scene::new();
            draw_node_box(&mut scene, &node, transform, 1.);
            assert!(matches!(
                scene.commands[0],
                crate::PaintCommand::Fill { .. }
            ));
        }
        node.paint.border_radii.top_left = 2.;
        let mut scene = Scene::new();
        draw_node_box(&mut scene, &node, Affine::IDENTITY, 1.);
        assert!(matches!(
            scene.commands[0],
            crate::PaintCommand::Fill { .. }
        ));
    }

    #[test]
    fn inset_shadow_follows_background_and_continuous_clip_without_expanding_bounds() {
        let mut node = test_node(0, [20., 20., 80., 80.]);
        node.paint.background = Some(Color::WHITE);
        node.paint.border_radii = CornerRadii::uniform(16.);
        node.paint.corner_smoothing = 1.;
        node.paint.shadows.push(Shadow {
            inset: true,
            offset_x: 2.,
            offset_y: 3.,
            spread: 4.,
            std_dev: 5.,
            color: Color::BLACK,
            radius: None,
        });
        assert_eq!(visual_bounds(&node), Rect::new(20., 20., 80., 80.));
        let mut scene = Scene::new();
        draw_node_box(&mut scene, &node, Affine::IDENTITY, 1.);
        assert!(matches!(
            scene.commands[0],
            crate::PaintCommand::BoxShadow { std_dev: 0., .. }
        ));
        let crate::PaintCommand::PushClip { clip, .. } = &scene.commands[1] else {
            panic!("inset requires contour clip");
        };
        assert_eq!(
            clip.to_path(0.1),
            corner_shape(Rect::new(20., 20., 80., 80.), node.paint.border_radii, 1.).to_path(0.1)
        );
        let crate::PaintCommand::InsetBoxShadow {
            hole,
            std_dev,
            corner_smoothing,
            ..
        } = &scene.commands[2]
        else {
            panic!("missing inset");
        };
        assert_eq!(*hole, Rect::new(26., 27., 78., 79.));
        assert_eq!(*std_dev, 5.);
        assert_eq!(*corner_smoothing, 1.);
    }

    #[test]
    fn outer_shadow_excludes_translucent_continuous_panel_interior() {
        let mut node = test_node(0, [32., 32., 96., 96.]);
        node.paint.background = Some(Color::from_rgba8(255, 255, 255, 128));
        node.paint.border_radii = CornerRadii::uniform(16.);
        node.paint.corner_smoothing = 1.;
        node.paint.shadows.push(Shadow {
            inset: false,
            offset_x: 0.,
            offset_y: 4.,
            spread: -1.,
            std_dev: 6.,
            color: Color::BLACK,
            radius: None,
        });
        let mut scene = Scene::new();
        draw_node_box(&mut scene, &node, Affine::IDENTITY, 1.);
        let crate::PaintCommand::PushClip { clip, .. } = &scene.commands[0] else {
            panic!("outer shadow must be cut out");
        };
        assert_eq!(clip.winding((64., 64.).into()), 0);
        assert_ne!(clip.winding((64., 102.).into()), 0);
        assert_ne!(
            clip.winding((33., 33.).into()),
            0,
            "continuous corner cutout preserves the exposed corner shadow"
        );
        assert!(matches!(
            scene.commands[1],
            crate::PaintCommand::BoxShadow { .. }
        ));
        assert!(matches!(scene.commands[2], crate::PaintCommand::PopLayer));
        assert!(visual_bounds(&node).y1 > 96.);
        node.paint.shadows[0].spread = -40.;
        scene = Scene::new();
        draw_node_box(&mut scene, &node, Affine::IDENTITY, 1.);
        assert!(
            !scene.commands.iter().any(
                |c| matches!(c, crate::PaintCommand::BoxShadow { std_dev, .. } if *std_dev > 0.)
            )
        );
    }

    #[test]
    fn native_motion_replaces_the_authored_target_transform() {
        let mut tree = taffy::TaffyTree::<()>::new();
        let node_id = tree.new_leaf(taffy::Style::default()).unwrap();
        let mut node = PlacedNode {
            node_id,
            parent_node_id: None,
            depth: 0,
            world_transform: Affine::IDENTITY,
            world_opacity: 1.0,
            rect: [0.0; 4],
            content_origin: [0.0; 2],
            content_size: [0.0; 2],
            clip: None,
            clip_radius: 0.0,
            clip_radii: CornerRadii::default(),
            clip_depth: None,
            own_clip: None,
            own_clip_radius: 0.0,
            own_clip_radii: CornerRadii::default(),
            border_widths: [0.0; 4],
            paint_border_widths: [0.0; 4],
            scroll: Default::default(),
            paint: Default::default(),
        };
        node.paint.runtime_transform = Some([1.0, 0.0, 0.0, 1.0, 16.0, 0.0]);
        node.paint.motion_transform = MotionTransform::Affine([1.0, 0.0, 0.0, 1.0, 8.0, 0.0]);

        let (_, presented) = resolve_local_transforms(&node);

        assert_eq!(presented, Affine::translate((8.0, 0.0)));
    }

    #[test]
    fn untransformed_node_reuses_the_parent_matrix_exactly() {
        let mut node = test_node(0, [20., 30., 140., 90.]);
        node.paint.transform_origin = [
            IrLength::Percent { value: 0.3 },
            IrLength::Percent { value: 0.7 },
        ];
        let parent = Affine::new([1.25, 0.1, -0.05, 0.9, 17., 23.]);
        assert_eq!(resolve_node_transform(&node, parent), parent);
    }

    #[test]
    #[ignore = "manual CPU profile"]
    fn profile_untransformed_node_resolution() {
        fn previous(node: &PlacedNode, parent_transform: Affine) -> Affine {
            let [x0, y0, x1, y1] = node.rect;
            let resolve = |length: &IrLength, size: f32| match length {
                IrLength::Px { value } => f64::from(*value),
                IrLength::Percent { value } => f64::from(*value * size),
                IrLength::Auto => 0.,
            };
            let (static_transform, runtime_transform) = resolve_local_transforms(node);
            let origin = kurbo::Vec2::new(
                f64::from(x0) + resolve(&node.paint.transform_origin[0], x1 - x0),
                f64::from(y0) + resolve(&node.paint.transform_origin[1], y1 - y0),
            );
            parent_transform
                * Affine::translate(origin)
                * static_transform
                * runtime_transform
                * Affine::translate(-origin)
        }
        fn median(values: &mut [f64]) -> f64 {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        }
        let node = test_node(0, [20., 30., 140., 90.]);
        let parent = Affine::new([1.25, 0.1, -0.05, 0.9, 17., 23.]);
        let mut fast = Vec::new();
        let mut old = Vec::new();
        for sample in 0..10 {
            let started = std::time::Instant::now();
            for _ in 0..1_000_000 {
                let result = if sample % 2 == 0 {
                    resolve_node_transform(
                        std::hint::black_box(&node),
                        std::hint::black_box(parent),
                    )
                } else {
                    previous(std::hint::black_box(&node), std::hint::black_box(parent))
                };
                std::hint::black_box(result);
            }
            let elapsed = started.elapsed().as_secs_f64() * 1e9 / 1_000_000.;
            if sample % 2 == 0 {
                fast.push(elapsed);
            } else {
                old.push(elapsed);
            }
        }
        eprintln!(
            "untransformed resolve ns/node: old={:.2} fast={:.2}",
            median(&mut old),
            median(&mut fast)
        );
    }

    #[test]
    #[ignore = "manual CPU profile"]
    fn profile_hidden_scrollbar_visibility() {
        fn median(values: &mut [f64]) -> f64 {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        }
        let node = test_node(0, [20., 30., 140., 90.]);
        let viewport = Rect::new(0., 0., 800., 600.);
        let mut fast = Vec::new();
        let mut old = Vec::new();
        for sample in 0..10 {
            let started = std::time::Instant::now();
            for _ in 0..1_000_000 {
                let result = if sample % 2 == 0 {
                    let node = std::hint::black_box(&node);
                    node.scroll.opacity > 0.0
                        && paints_viewport(
                            node,
                            std::hint::black_box(Affine::IDENTITY),
                            std::hint::black_box(viewport),
                        )
                } else {
                    paints_viewport(
                        std::hint::black_box(&node),
                        std::hint::black_box(Affine::IDENTITY),
                        std::hint::black_box(viewport),
                    )
                };
                std::hint::black_box(result);
            }
            let elapsed = started.elapsed().as_secs_f64() * 1e9 / 1_000_000.;
            if sample % 2 == 0 {
                fast.push(elapsed);
            } else {
                old.push(elapsed);
            }
        }
        eprintln!(
            "hidden scrollbar visibility ns/node: old={:.2} fast={:.2}",
            median(&mut old),
            median(&mut fast)
        );
    }

    #[test]
    #[ignore = "manual CPU profile"]
    fn profile_recorded_background_fill() {
        fn median(values: &mut [f64]) -> f64 {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        }
        const ITERATIONS: usize = 200_000;
        let rect = Rect::new(20., 30., 140., 90.);
        let radii = CornerRadii::default();
        let mut scene = Scene::new();
        let mut fast = Vec::new();
        let mut old = Vec::new();
        for sample in 0..10 {
            let started = std::time::Instant::now();
            for _ in 0..ITERATIONS {
                scene.reset();
                let shape =
                    corner_shape(std::hint::black_box(rect), std::hint::black_box(radii), 0.);
                if sample % 2 == 0 {
                    scene.fill_paint_shape(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        Color::BLACK,
                        None,
                        shape,
                    );
                } else {
                    // The previous representation retained this fallback path
                    // beside every analytical rectangle, even though wgpu
                    // consumed only the primitive.
                    let fallback = shape.to_path(0.1);
                    std::hint::black_box(&fallback);
                    scene.fill_paint_shape(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        Color::BLACK,
                        None,
                        shape,
                    );
                }
                std::hint::black_box(scene.commands.len());
            }
            let elapsed = started.elapsed().as_secs_f64() * 1e9 / ITERATIONS as f64;
            if sample % 2 == 0 {
                fast.push(elapsed);
            } else {
                old.push(elapsed);
            }
        }
        eprintln!(
            "background fill ns/op: old={:.2} fast={:.2}",
            median(&mut old),
            median(&mut fast)
        );
    }

    #[test]
    #[ignore = "manual CPU profile"]
    fn profile_preorder_subtree_walk() {
        fn previous(mut depths: &[usize]) -> usize {
            let mut visited = 0;
            while let Some(&depth) = depths.first() {
                let len = depths[1..]
                    .iter()
                    .position(|child| *child <= depth)
                    .map_or(depths.len(), |index| index + 1);
                visited += 1 + previous(&depths[1..len]);
                depths = &depths[len..];
            }
            visited
        }
        fn cursor(depths: &[usize], at: &mut usize) -> usize {
            let depth = depths[*at];
            *at += 1;
            let mut visited = 1;
            while *at < depths.len() && depths[*at] > depth {
                visited += cursor(depths, at);
            }
            visited
        }
        fn fast(depths: &[usize]) -> usize {
            let mut at = 0;
            let mut visited = 0;
            while at < depths.len() {
                visited += cursor(depths, &mut at);
            }
            visited
        }
        fn median(values: &mut [f64]) -> f64 {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        }

        const NODES: usize = 256;
        const ITERATIONS: usize = 2_000;
        let depths: Vec<_> = (0..NODES).collect();
        assert_eq!(previous(&depths), NODES);
        assert_eq!(fast(&depths), NODES);
        let mut old = Vec::new();
        let mut linear = Vec::new();
        for sample in 0..10 {
            let started = std::time::Instant::now();
            for _ in 0..ITERATIONS {
                let visited = if sample % 2 == 0 {
                    fast(std::hint::black_box(&depths))
                } else {
                    previous(std::hint::black_box(&depths))
                };
                std::hint::black_box(visited);
            }
            let elapsed = started.elapsed().as_secs_f64() * 1e9 / ITERATIONS as f64;
            if sample % 2 == 0 {
                linear.push(elapsed);
            } else {
                old.push(elapsed);
            }
        }
        eprintln!(
            "256-deep preorder walk ns/tree: old={:.2} linear={:.2}",
            median(&mut old),
            median(&mut linear)
        );
    }

    #[test]
    #[ignore = "manual CPU profile"]
    fn profile_subtree_ink_culling() {
        fn encode<const SUBTREE_CULL: bool>(
            nodes: &[PlacedNode],
            scene: &mut Scene,
            text: &mut TextContext,
            scratch: &mut SceneScratch,
            viewport: Rect,
        ) {
            scene.reset();
            if SUBTREE_CULL {
                prepare_subtree_ink(nodes, &mut scratch.subtree_ink, &mut scratch.subtree_stack);
            }
            Encoder {
                tcx: text,
                device: Affine::IDENTITY,
                bg: viewport,
                viewport,
                device_scale: 1.,
                use_presentations: true,
                parts: None,
                flights: &[],
                text_raster: None,
                openings: &scratch.embedded_view_openings,
            }
            .encode_nodes::<SUBTREE_CULL>(
                scene,
                nodes,
                &scratch.subtree_ink,
                Affine::IDENTITY,
                viewport,
                TextRaster::RESTING,
            );
            std::hint::black_box(scene.commands.len());
        }
        fn median(values: &mut [f64]) -> f64 {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        }

        let viewport = Rect::new(0., 0., 800., 600.);
        let mut nodes = vec![test_node(0, [0., 0., 800., 96_000.])];
        for row in 0..4_000 {
            let y = row as f32 * 24.;
            nodes.push(test_node(1, [0., y, 800., y + 20.]));
            nodes.push(test_node(2, [8., y + 2., 300., y + 18.]));
        }
        crate::layout::refresh_presentations(&mut nodes);
        assert!(should_prepare_subtree_ink(&nodes, viewport));

        let mut scene = Scene::new();
        let mut text = TextContext::new();
        let mut scratch = SceneScratch::default();
        encode::<false>(&nodes, &mut scene, &mut text, &mut scratch, viewport);
        encode::<true>(&nodes, &mut scene, &mut text, &mut scratch, viewport);

        const ITERATIONS: usize = 100;
        let mut direct = Vec::new();
        let mut ink = Vec::new();
        for sample in 0..10 {
            let started = std::time::Instant::now();
            for _ in 0..ITERATIONS {
                if sample % 2 == 0 {
                    encode::<false>(&nodes, &mut scene, &mut text, &mut scratch, viewport);
                } else {
                    encode::<true>(&nodes, &mut scene, &mut text, &mut scratch, viewport);
                }
            }
            let elapsed = started.elapsed().as_secs_f64() * 1e6 / ITERATIONS as f64;
            if sample % 2 == 0 {
                direct.push(elapsed);
            } else {
                ink.push(elapsed);
            }
        }
        let tall_viewport = Rect::new(0., 0., 800., 96_000.);
        assert!(!should_prepare_subtree_ink(&nodes, tall_viewport));
        const HEURISTIC_ITERATIONS: usize = 10_000;
        let mut heuristic = Vec::new();
        for _ in 0..10 {
            let started = std::time::Instant::now();
            for _ in 0..HEURISTIC_ITERATIONS {
                std::hint::black_box(should_prepare_subtree_ink(
                    std::hint::black_box(&nodes),
                    std::hint::black_box(tall_viewport),
                ));
            }
            heuristic.push(started.elapsed().as_secs_f64() * 1e6 / HEURISTIC_ITERATIONS as f64);
        }
        eprintln!(
            "4000-row scene us/frame: direct={:.2} subtree-ink={:.2}; all-visible sampling us/frame={:.2}",
            median(&mut direct),
            median(&mut ink),
            median(&mut heuristic),
        );
    }

    #[test]
    fn shadow_geometry_preserves_vello_parameters() {
        let shadow = Shadow {
            inset: false,
            offset_x: 6.0,
            offset_y: -4.0,
            spread: 3.0,
            std_dev: 7.5,
            color: Color::BLACK,
            radius: None,
        };
        let (rect, radius, std_dev) =
            shadow_geometry(Rect::new(10.0, 20.0, 110.0, 120.0), 8.0, &shadow);

        assert_eq!(rect, Rect::new(13.0, 13.0, 119.0, 119.0));
        assert_eq!(radius, 11.0);
        assert_eq!(std_dev, 7.5);
    }
    #[test]
    fn shadow_radius_can_be_independent_from_node_radius_and_spread() {
        let shadow = Shadow {
            inset: false,
            offset_x: 0.0,
            offset_y: 0.0,
            spread: -20.0,
            std_dev: 2.0,
            color: Color::BLACK,
            radius: Some(24.0),
        };
        let (_, radius, _) = shadow_geometry(Rect::new(0.0, 0.0, 100.0, 100.0), 8.0, &shadow);

        assert_eq!(radius, 24.0);
    }
    fn test_node(depth: usize, rect: [f32; 4]) -> PlacedNode {
        let mut tree = taffy::TaffyTree::<()>::new();
        let node_id = tree.new_leaf(taffy::Style::default()).unwrap();
        let mut node = PlacedNode {
            node_id,
            parent_node_id: None,
            depth: 0,
            world_transform: Affine::IDENTITY,
            world_opacity: 1.0,
            rect: [0.0; 4],
            content_origin: [0.0; 2],
            content_size: [0.0; 2],
            clip: None,
            clip_radius: 0.0,
            clip_radii: CornerRadii::default(),
            clip_depth: None,
            own_clip: None,
            own_clip_radius: 0.0,
            own_clip_radii: CornerRadii::default(),
            border_widths: [0.0; 4],
            paint_border_widths: [0.0; 4],
            scroll: Default::default(),
            paint: Default::default(),
        };
        node.depth = depth;
        node.rect = rect;
        node.paint.background = Some(Color::BLACK);
        node
    }

    #[test]
    fn hosted_sibling_runs_stop_at_the_slot_ancestors_and_joined_outlines() {
        let mut nodes: Vec<_> = [0, 1, 2, 1, 2, 1, 2, 2, 1, 1, 2, 1, 0, 0]
            .into_iter()
            .map(|depth| test_node(depth, [0., 0., 40., 20.]))
            .collect();
        nodes[8].paint.flags = nodes[8]
            .paint
            .flags
            .with_joined_edge(Some(plico::JoinedEdge::new(false, true)));
        let runs = hosted_runs::HostedSiblingRuns::new(&nodes, 6, []);
        let ranges: Vec<_> = (0..nodes.len())
            .filter_map(|start| runs.end(start).map(|end| start..end))
            .collect();
        assert_eq!(ranges, [1..5, 9..12, 12..14]);
        assert_eq!(runs.owner(4), 1);
        assert_eq!(runs.owner(6), 6);
        assert_eq!(runs.owner(10), 9);
        let with_scrollport = hosted_runs::HostedSiblingRuns::new(&nodes, 6, [3]);
        let ranges: Vec<_> = (0..nodes.len())
            .filter_map(|start| with_scrollport.end(start).map(|end| start..end))
            .collect();
        assert_eq!(ranges, [9..12, 12..14]);
        let with_two_scrollports = hosted_runs::HostedSiblingRuns::new(&nodes, 6, [3, 10]);
        let ranges: Vec<_> = (0..nodes.len())
            .filter_map(|start| with_two_scrollports.end(start).map(|end| start..end))
            .collect();
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], 12..14);
    }

    fn encoded(nodes: &[PlacedNode]) -> Scene {
        let mut scene = Scene::new();
        build_scene_scaled_layers(
            &mut scene,
            &[nodes],
            &mut TextContext::new(),
            100,
            100,
            Color::TRANSPARENT,
            1.0,
        );
        scene
    }

    #[test]
    fn dirty_leaf_invalidates_its_aligned_sibling_run() {
        let mut tree = taffy::TaffyTree::<()>::new();
        let mut nodes = vec![test_node(0, [0., 0., 100., 100.])];
        nodes[0].node_id = tree.new_leaf(taffy::Style::default()).unwrap();
        let root = nodes[0].node_id;
        for index in 0..192 {
            let x = (index % 24) as f32 * 4.;
            let y = (index / 24) as f32 * 4.;
            let mut node = test_node(1, [x, y, x + 4., y + 4.]);
            node.node_id = tree.new_leaf(taffy::Style::default()).unwrap();
            node.parent_node_id = Some(root);
            nodes.push(node);
        }
        let mut parts = SceneParts::default();
        let mut scratch = SceneScratch::default();
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let mut patch = |nodes: &[PlacedNode], dirty: Option<&HashSet<NodeId>>| {
            patch_presented_scene(
                &mut scene,
                nodes,
                &[],
                &mut text,
                (100, 100),
                Color::TRANSPARENT,
                1.,
                &mut parts,
                &mut scratch,
                dirty,
                &[],
            );
            let flattened = scene.flattened();
            assert_eq!(flattened.commands, encoded(nodes).commands);
            (parts.rebuilt, parts.reused)
        };
        patch(&nodes, None);
        nodes[90].paint.background = Some(Color::WHITE);
        let dirty = HashSet::from([root, nodes[90].node_id]);
        let (rebuilt, reused) = patch(&nodes, Some(&dirty));
        assert_eq!(rebuilt, 2);
        assert!(reused > 0);
    }

    #[test]
    fn presented_opacity_group_keeps_its_child_snapshot() {
        use crate::paint::{PaintCommand, prepared::PreparedCommands};

        let mut tree = taffy::TaffyTree::<()>::new();
        let mut parent = test_node(0, [0., 0., 40., 40.]);
        parent.node_id = tree.new_leaf(taffy::Style::default()).unwrap();
        parent.paint.background = None;
        parent.paint.opacity = 0.6;
        let mut child = test_node(1, [4., 4., 36., 36.]);
        child.node_id = tree.new_leaf(taffy::Style::default()).unwrap();
        child.parent_node_id = Some(parent.node_id);
        let mut sibling = test_node(0, [64., 0., 100., 40.]);
        sibling.node_id = tree.new_leaf(taffy::Style::default()).unwrap();
        let mut nodes = [parent, child, sibling];
        crate::layout::refresh_presentations(&mut nodes);
        let mut parts = SceneParts::default();
        let mut scratch = SceneScratch::default();
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        patch_presented_scene(
            &mut scene,
            &nodes,
            &[],
            &mut text,
            (100, 100),
            Color::TRANSPARENT,
            1.,
            &mut parts,
            &mut scratch,
            None,
            &[],
        );

        let replay = PreparedCommands::expand_for_replay(&scene, None, true);
        assert_eq!(replay.len(), 4);
        assert!(matches!(
            replay.get(1),
            Some(PaintCommand::Fragment { scene, .. })
                if scene.shares_commands_with(&parts.by_node[&nodes[1].node_id].scene)
        ));
        assert_eq!(scene.flattened().commands, encoded(&nodes).commands);

        nodes[2].paint.background = Some(Color::WHITE);
        patch_presented_scene(
            &mut scene,
            &nodes,
            &[],
            &mut text,
            (100, 100),
            Color::TRANSPARENT,
            1.,
            &mut parts,
            &mut scratch,
            Some(&HashSet::from([nodes[2].node_id])),
            &[],
        );
        let updated = PreparedCommands::expand_for_replay(&scene, None, true);
        let [
            Some(PaintCommand::Fragment { scene: before, .. }),
            Some(PaintCommand::Fragment { scene: after, .. }),
        ] = [replay.get(1), updated.get(1)]
        else {
            panic!("expected a retained body in both frames");
        };
        assert!(before.shares_commands_with(after));
        assert_eq!(scene.flattened().commands, encoded(&nodes).commands);
    }

    #[test]
    fn presented_scene_reuses_the_transform_shared_with_hit_testing() {
        let mut parent = test_node(0, [0., 0., 40., 40.]);
        parent.paint.runtime_transform = Some([1., 0., 0., 1., 12., 3.]);
        parent.paint.opacity = 0.5;
        let mut child = test_node(1, [4., 5., 20., 25.]);
        child.paint.runtime_transform = Some([1., 0., 0., 1., 2., -1.]);
        child.paint.opacity = 0.5;
        let mut nodes = [parent, child];
        crate::layout::refresh_presentations(&mut nodes);

        assert_eq!(nodes[0].world_transform, Affine::translate((12., 3.)));
        assert_eq!(nodes[1].world_transform, Affine::translate((14., 2.)));
        assert_eq!(nodes[1].world_opacity, 0.25);

        let ordinary = encoded(&nodes);
        let mut presented = Scene::new();
        build_presented_scene_scaled_layers(
            &mut presented,
            &[&nodes],
            &mut TextContext::new(),
            100,
            100,
            Color::TRANSPARENT,
            1.,
        );
        assert_eq!(presented.commands, ordinary.commands);
    }

    #[test]
    fn presented_scene_culls_offscreen_subtrees_but_keeps_transformed_overflow() {
        let parent = test_node(0, [200., 200., 240., 240.]);
        let mut hidden_text = test_node(1, [204., 204., 230., 220.]);
        hidden_text.paint.text = Some(Arc::from("Must not shape"));
        let sibling = test_node(0, [10., 10., 30., 30.]);
        let mut nodes = [parent, hidden_text, sibling.clone()];
        crate::layout::refresh_presentations(&mut nodes);
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        build_presented_scene_scaled_layers(
            &mut scene,
            &[&nodes],
            &mut text,
            100,
            100,
            Color::TRANSPARENT,
            1.,
        );
        assert_eq!(scene.commands, encoded(&[sibling]).commands);
        assert_eq!(text.cache_entries(), (0, 0));

        let parent = test_node(0, [200., 200., 240., 240.]);
        let mut overflowing = test_node(1, [204., 204., 230., 220.]);
        overflowing.paint.runtime_transform = Some([1., 0., 0., 1., -200., -200.]);
        let mut nodes = [parent.clone(), overflowing];
        crate::layout::refresh_presentations(&mut nodes);
        let mut scene = Scene::new();
        build_presented_scene_scaled_layers(
            &mut scene,
            &[&nodes],
            &mut TextContext::new(),
            100,
            100,
            Color::TRANSPARENT,
            1.,
        );
        assert!(scene.commands.len() > encoded(&[parent]).commands.len());
    }

    #[test]
    fn unclipped_widget_overflow_disables_layout_box_culling() {
        let mut fragment = Scene::new();
        fragment.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::BLACK,
            None,
            &Rect::new(-200., -200., -180., -180.),
        );
        let mut node = test_node(0, [200., 200., 240., 240.]);
        node.paint.background = None;
        node.content_origin = [200., 200.];
        node.paint.widget = Some(Arc::new(fragment));
        crate::layout::refresh_presentations(std::slice::from_mut(&mut node));
        assert!(!paint_is_cullable(&node));

        let mut scene = Scene::new();
        build_presented_scene_scaled_layers(
            &mut scene,
            &[std::slice::from_ref(&node)],
            &mut TextContext::new(),
            100,
            100,
            Color::TRANSPARENT,
            1.,
        );
        let scene = scene.flattened();
        let crate::PaintCommand::Fill {
            transform, shape, ..
        } = &scene.commands[0]
        else {
            panic!("unclipped widget overflow should remain in the scene");
        };
        assert!(rect_intersects(
            transform.transform_rect_bbox(shape.bounding_box()),
            Rect::new(0., 0., 100., 100.),
        ));
    }

    #[test]
    fn subtree_ink_prepass_is_selected_only_for_cullable_nested_work() {
        let root = test_node(0, [0., 0., 100., 100.]);
        let mut nodes = vec![root.clone()];
        for row in 0..64 {
            let y = 200. + row as f32 * 24.;
            nodes.push(test_node(1, [0., y, 100., y + 20.]));
            let mut text = test_node(2, [4., y + 2., 96., y + 18.]);
            text.paint.text = Some(Arc::from("Offscreen retained row"));
            nodes.push(text);
        }
        let visible = test_node(1, [8., 8., 32., 32.]);
        nodes.push(visible.clone());
        crate::layout::refresh_presentations(&mut nodes);
        let viewport = Rect::new(0., 0., 100., 100.);
        assert!(should_prepare_subtree_ink(&nodes, viewport));

        let mut scene = Scene::new();
        let mut text = TextContext::new();
        let mut scratch = SceneScratch::default();
        build_presented_scene_scaled_layers_with_scratch(
            &mut scene,
            &[&nodes],
            &mut text,
            100,
            100,
            Color::TRANSPARENT,
            1.,
            &mut scratch,
        );
        assert_eq!(scene.commands, encoded(&[root, visible]).commands);
        assert_eq!(text.cache_entries(), (0, 0));
        let capacity = scratch.subtree_ink.capacity();
        let allocation = scratch.subtree_ink.as_ptr();
        assert!(capacity >= nodes.len());
        build_presented_scene_scaled_layers_with_scratch(
            &mut scene,
            &[&nodes],
            &mut text,
            100,
            100,
            Color::TRANSPARENT,
            1.,
            &mut scratch,
        );
        assert_eq!(scratch.subtree_ink.capacity(), capacity);
        assert_eq!(scratch.subtree_ink.as_ptr(), allocation);

        let mut visible_nodes = vec![test_node(0, [0., 0., 100., 100.])];
        visible_nodes.extend((0..64).map(|_| test_node(1, [8., 8., 32., 32.])));
        crate::layout::refresh_presentations(&mut visible_nodes);
        assert!(!should_prepare_subtree_ink(&visible_nodes, viewport));
    }

    #[test]
    fn foreground_blur_expands_bounds_and_shares_opacity_layer() {
        let mut node = test_node(0, [20., 20., 40., 40.]);
        node.paint.foreground_blur = 3.;
        node.paint.opacity = 0.5;
        assert_eq!(visual_bounds(&node), Rect::new(11., 11., 49., 49.));
        let scene = encoded(&[node]);
        let filters: Vec<_> = scene
            .commands
            .iter()
            .filter_map(|command| match command {
                crate::PaintCommand::PushLayer {
                    alpha,
                    filter: Some(filter),
                    ..
                } => Some((*alpha, filter)),
                _ => None,
            })
            .collect();
        assert_eq!(filters.len(), 1);
        assert_eq!(filters[0].0, 0.5);
        assert_eq!(filters[0].1.sigma, 3.);
        let mut edge = test_node(0, [-9., 20., -1., 40.]);
        assert!(!paints_viewport(
            &edge,
            Affine::IDENTITY,
            Rect::new(0., 0., 100., 100.)
        ));
        edge.paint.foreground_blur = 3.;
        assert!(paints_viewport(
            &edge,
            Affine::IDENTITY,
            Rect::new(0., 0., 100., 100.)
        ));
    }

    #[test]
    fn zero_opacity_skips_descendants_but_not_siblings() {
        let mut hidden = test_node(0, [0., 0., 50., 50.]);
        hidden.paint.opacity = 0.;
        let child = test_node(1, [0., 0., 20., 20.]);
        let sibling = test_node(0, [50., 50., 80., 80.]);
        assert_eq!(
            encoded(&[hidden, child, sibling.clone()]).commands,
            encoded(&[sibling]).commands
        );
    }

    #[test]
    fn ancestor_clip_culls_paint_inside_window() {
        let mut parent = test_node(0, [0., 0., 20., 20.]);
        parent.own_clip = Some([f32::NEG_INFINITY, 0., f32::INFINITY, 20.]);
        let child = test_node(1, [30., 30., 50., 50.]);
        assert_eq!(
            encoded(&[parent.clone(), child]).commands,
            encoded(&[parent]).commands
        );
    }

    #[test]
    fn ancestor_clip_culls_overlay_scrollbars_with_their_node() {
        let mut parent = test_node(0, [0., 0., 20., 20.]);
        parent.own_clip = Some([0., 0., 20., 20.]);
        let mut child = test_node(1, [30., 30., 50., 50.]);
        child.paint.background = None;
        child.scroll = crate::layout::ScrollMetrics {
            port: child.rect,
            scrollable: [false, true],
            range: [0., 100.],
            offset: [0., 50.],
            opacity: 1.,
            interaction: 0,
        };
        assert_eq!(
            encoded(&[parent.clone(), child]).commands,
            encoded(&[parent]).commands
        );
    }

    #[test]
    fn offscreen_parent_does_not_hide_overflowing_or_transformed_children() {
        let parent = test_node(0, [200., 200., 220., 220.]);
        let child = test_node(1, [10., 10., 30., 30.]);
        assert!(!encoded(&[parent.clone(), child]).commands.is_empty());
        let mut child = test_node(1, [200., 200., 220., 220.]);
        child.paint.runtime_transform = Some([1., 0., 0., 1., -190., -190.]);
        assert!(!encoded(&[parent, child]).commands.is_empty());
    }

    #[test]
    fn rotated_unbounded_clip_is_not_used_for_culling() {
        assert!(
            clip_bounds(
                [f32::NEG_INFINITY, 0., f32::INFINITY, 20.],
                Affine::rotate(0.5)
            )
            .is_none()
        );
    }

    #[test]
    fn clipped_text_does_not_populate_scene_text_caches() {
        let mut parent = test_node(0, [0., 0., 20., 20.]);
        parent.own_clip = Some([0., 0., 20., 20.]);
        let mut child = test_node(1, [30., 30., 50., 50.]);
        child.paint.text = Some(Arc::from("Must not shape"));
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        build_scene_scaled_layers(
            &mut scene,
            &[&[parent, child]],
            &mut text,
            100,
            100,
            Color::TRANSPARENT,
            1.,
        );
        assert_eq!(text.cache_entries(), (0, 0));
    }

    #[test]
    fn transformed_clip_keeps_transformed_child_visible() {
        let mut parent = test_node(0, [200., 200., 220., 220.]);
        parent.own_clip = Some(parent.rect);
        parent.paint.runtime_transform = Some([1., 0., 0., 1., -190., -190.]);
        let child = test_node(1, [200., 200., 220., 220.]);
        let baseline = encoded(&[parent.clone()]).commands.len();
        assert!(encoded(&[parent, child]).commands.len() > baseline);
    }
}
