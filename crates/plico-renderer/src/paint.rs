//! Wabou's retained 2D paint command stream.
//!
//! Vello GPU builds viewport-specific strips eagerly, so widgets cannot retain
//! and append a `vello_gpu::Scene` directly. This small command stream is the
//! stable fragment boundary owned by Wabou; the window and headless renderers
//! replay it straight into Vello GPU at the end of a frame.

use std::sync::Arc;

use kurbo::{Affine, Rect, Shape, Stroke, Vec2};
use peniko::{BlendMode, Brush, BrushRef, Color, Fill, FontData, ImageBrushRef, Style, StyleRef};

use crate::{PaintShape, ShaderEffect};

/// Immutable identity and backend payload for a GPU-produced image.
///
/// A new handle revision must be recorded whenever the producer changes the
/// pixels. This keeps retained-scene equality and damage tracking correct even
/// though the underlying GPU allocation remains stable.
#[derive(Clone)]
pub struct ExternalSurface {
    id: u64,
    revision: u64,
    dimensions: [u32; 2],
    backend: &'static str,
    resource: Arc<dyn std::any::Any + Send + Sync>,
}

impl ExternalSurface {
    /// Construct a typed backend surface handle.
    pub fn new<T: std::any::Any + Send + Sync>(
        id: u64,
        revision: u64,
        dimensions: [u32; 2],
        backend: &'static str,
        resource: Arc<T>,
    ) -> Self {
        Self {
            id,
            revision,
            dimensions,
            backend,
            resource,
        }
    }

    /// Returns the stable identity assigned by the producer.
    pub const fn id(&self) -> u64 {
        self.id
    }
    /// Returns the producer-defined content revision.
    pub const fn revision(&self) -> u64 {
        self.revision
    }
    /// Returns the surface dimensions in physical pixels.
    pub const fn dimensions(&self) -> [u32; 2] {
        self.dimensions
    }
    /// Returns the renderer backend that owns this surface.
    pub const fn backend(&self) -> &'static str {
        self.backend
    }
    /// Borrows the renderer-specific resource when its concrete type matches.
    pub fn downcast_ref<T: std::any::Any>(&self) -> Option<&T> {
        self.resource.downcast_ref()
    }
}

impl std::fmt::Debug for ExternalSurface {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ExternalSurface")
            .field("id", &self.id)
            .field("revision", &self.revision)
            .field("dimensions", &self.dimensions)
            .field("backend", &self.backend)
            .finish_non_exhaustive()
    }
}

impl PartialEq for ExternalSurface {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.revision == other.revision
            && self.dimensions == other.dimensions
            && self.backend == other.backend
            && Arc::ptr_eq(&self.resource, &other.resource)
    }
}

/// Font variation coordinate in normalized OpenType representation.
pub type NormalizedCoord = i16;

/// A positioned glyph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// Glyph identifier in the selected font.
    pub id: u32,
    /// Horizontal glyph origin.
    pub x: f32,
    /// Vertical glyph origin.
    pub y: f32,
}

/// Parsed SVG content retained independently of the viewport-specific Vello GPU scene.
#[derive(Clone)]
pub struct SvgDocument(pub Arc<crate::svg::usvg::Tree>);

impl std::fmt::Debug for SvgDocument {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SvgDocument")
            .finish_non_exhaustive()
    }
}

impl PartialEq for SvgDocument {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// A sampled picture that can be desaturated at draw time.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureSource {
    /// An immutable bitmap and its sampler.
    Bitmap(peniko::ImageBrush),
    /// A retained vector document.
    Svg(SvgDocument),
    /// A vector document rotated around its center in sixteenths of a degree.
    RotatedSvg(SvgDocument, u16),
}

/// One retained drawing operation.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum PaintCommand {
    /// An independently encoded, balanced retained subtree.
    Fragment { scene: Scene, transform: Affine },
    /// A host-native ordinary paragraph in logical coordinates.
    Paragraph {
        request: Arc<crate::paragraph::ParagraphRequest>,
        transform: Affine,
    },
    /// A native paragraph rendered with the raster phase of its resting position.
    MovingParagraph {
        request: Arc<crate::paragraph::ParagraphRequest>,
        transform: Affine,
        offset: [f64; 2],
    },
    /// Begin an isolated, clipped layer.
    PushLayer {
        /// Compositing mode.
        blend: BlendMode,
        /// Layer opacity.
        alpha: f32,
        /// Clip transform.
        transform: Affine,
        /// Clip outline.
        clip: PaintShape,
        /// Optional Vello GPU filter.
        filter: Option<Arc<crate::filter::Filter>>,
    },
    /// Begin a clip-only scope.
    PushClip { transform: Affine, clip: PaintShape },
    /// End the most recent layer or clip.
    PopLayer,
    /// Stroke a path.
    Stroke {
        style: Stroke,
        transform: Affine,
        brush: Brush,
        brush_transform: Option<Affine>,
        shape: PaintShape,
    },
    /// Fill a path.
    Fill {
        fill: Fill,
        transform: Affine,
        brush: Brush,
        brush_transform: Option<Affine>,
        shape: PaintShape,
    },
    /// Remove prior premultiplied color and alpha in this shape.
    Erase {
        transform: Affine,
        shape: PaintShape,
        opacity: f32,
    },
    /// Draw positioned glyphs.
    GlyphRun {
        font: FontData,
        font_size: f32,
        hint: bool,
        normalized_coords: Arc<[NormalizedCoord]>,
        embolden: Vec2,
        style: Style,
        brush: Brush,
        brush_alpha: f32,
        transform: Affine,
        glyph_transform: Option<Affine>,
        glyphs: Arc<[Glyph]>,
    },
    /// Draw a blurred rounded rectangle.
    BoxShadow {
        transform: Affine,
        rect: Rect,
        brush: Color,
        radius: f64,
        std_dev: f64,
        corner_smoothing: f32,
        /// Snap in device space if the source edges were not already aligned.
        snap_to_pixels: bool,
    },
    /// Paint the complement of a blurred rounded hole within bounds.
    InsetBoxShadow {
        transform: Affine,
        bounds: Rect,
        hole: Rect,
        brush: Color,
        radius: f64,
        std_dev: f64,
        corner_smoothing: f32,
    },
    /// Apply per-instance color operations after sampling the source.
    FilteredPicture {
        source: PictureSource,
        tint: Option<Color>,
        grayscale: bool,
        transform: Affine,
    },
    /// Draw an already parsed SVG document.
    Svg {
        document: SvgDocument,
        transform: Affine,
    },
    /// Draw a renderer-owned custom WGSL effect surface.
    Shader {
        effect: ShaderEffect,
        transform: Affine,
    },
    /// Draw pixels produced directly into a backend GPU resource.
    ExternalSurface {
        surface: ExternalSurface,
        transform: Affine,
        alpha: f32,
    },
}

impl PaintCommand {
    fn transformed(mut self, parent: Affine) -> Self {
        if let Self::MovingParagraph { offset, .. } = &mut self {
            let [a, b, c, d, _, _] = parent.as_coeffs();
            let [x, y] = *offset;
            *offset = [a * x + c * y, b * x + d * y];
        }
        let transform = match &mut self {
            Self::Fragment { transform, .. }
            | Self::PushLayer { transform, .. }
            | Self::PushClip { transform, .. }
            | Self::Stroke { transform, .. }
            | Self::Fill { transform, .. }
            | Self::Erase { transform, .. }
            | Self::GlyphRun { transform, .. }
            | Self::BoxShadow { transform, .. }
            | Self::InsetBoxShadow { transform, .. }
            | Self::FilteredPicture { transform, .. }
            | Self::Svg { transform, .. }
            | Self::Shader { transform, .. }
            | Self::ExternalSurface { transform, .. }
            | Self::Paragraph { transform, .. }
            | Self::MovingParagraph { transform, .. } => transform,
            Self::PopLayer => return self,
        };
        *transform = parent * *transform;
        self
    }
}

/// Copy-on-write command storage: immutable scene snapshots share their commands.
#[derive(Clone, Debug, Default)]
pub struct CommandBuffer(Arc<CommandStorage>);

#[derive(Clone, Debug, Default)]
struct CommandStorage {
    commands: Vec<PaintCommand>,
    expanded: std::sync::OnceLock<ExpandedSize>,
}

impl PartialEq for CommandBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.0.commands == other.0.commands
    }
}

#[doc(hidden)]
pub mod prepared;

impl CommandBuffer {
    /// Discard shared commands without copying them first. Unique buffers keep capacity.
    pub fn clear(&mut self) {
        if let Some(storage) = Arc::get_mut(&mut self.0) {
            storage.commands.clear();
            storage.expanded.take();
        } else {
            self.0 = Arc::default();
        }
    }

    fn expanded_size(&self) -> ExpandedSize {
        *self.0.expanded.get_or_init(|| {
            let mut size = ExpandedSize {
                local_fills: true,
                ..Default::default()
            };
            for command in self.iter() {
                let next = match command {
                    PaintCommand::Fragment { scene, .. } => scene.commands.expanded_size(),
                    PaintCommand::Fill { brush, .. } => ExpandedSize {
                        commands: 1,
                        leading_fills: 1,
                        local_fills: matches!(brush, Brush::Solid(_)),
                        ..Default::default()
                    },
                    PaintCommand::PushClip { .. } => ExpandedSize {
                        commands: 1,
                        local_fills: true,
                        scope_depth: 1,
                        has_clip: true,
                        ..Default::default()
                    },
                    PaintCommand::PushLayer { .. } => ExpandedSize {
                        commands: 1,
                        scope_depth: 1,
                        ..Default::default()
                    },
                    PaintCommand::PopLayer => ExpandedSize {
                        commands: 1,
                        local_fills: true,
                        scope_depth: -1,
                        scope_floor: -1,
                        ..Default::default()
                    },
                    _ => ExpandedSize {
                        commands: 1,
                        ..Default::default()
                    },
                };
                if size.leading_fills == size.commands {
                    size.leading_fills += next.leading_fills;
                }
                size.commands += next.commands;
                size.local_fills &= next.local_fills;
                size.has_clip |= next.has_clip;
                size.scope_floor = size.scope_floor.min(size.scope_depth + next.scope_floor);
                size.scope_depth += next.scope_depth;
            }
            size
        })
    }

    fn matches_retained(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.matches_retained_slice(&other.0.commands)
    }

    /// Compare a flattened scope before allocating a separate command buffer.
    #[doc(hidden)]
    pub fn matches_retained_slice(&self, other: &[PaintCommand]) -> bool {
        self.len() == other.len()
            && self.iter().zip(other).all(|(a, b)| match (a, b) {
                (
                    PaintCommand::Fragment {
                        scene: a,
                        transform: ta,
                    },
                    PaintCommand::Fragment {
                        scene: b,
                        transform: tb,
                    },
                ) => ta == tb && a.commands.matches_retained(&b.commands),
                _ => a == b,
            })
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ExpandedSize {
    commands: usize,
    leading_fills: usize,
    local_fills: bool,
    has_clip: bool,
    scope_depth: i64,
    scope_floor: i64,
}

impl From<Vec<PaintCommand>> for CommandBuffer {
    fn from(commands: Vec<PaintCommand>) -> Self {
        Self(Arc::new(CommandStorage {
            commands,
            expanded: Default::default(),
        }))
    }
}
impl std::ops::Deref for CommandBuffer {
    type Target = Vec<PaintCommand>;
    fn deref(&self) -> &Self::Target {
        &self.0.commands
    }
}
impl std::ops::DerefMut for CommandBuffer {
    fn deref_mut(&mut self) -> &mut Self::Target {
        let storage = Arc::make_mut(&mut self.0);
        storage.expanded.take();
        &mut storage.commands
    }
}
impl IntoIterator for CommandBuffer {
    type Item = PaintCommand;
    type IntoIter = std::vec::IntoIter<PaintCommand>;
    fn into_iter(self) -> Self::IntoIter {
        Arc::try_unwrap(self.0)
            .map(|storage| storage.commands)
            .unwrap_or_else(|storage| storage.commands.clone())
            .into_iter()
    }
}
impl<'a> IntoIterator for &'a CommandBuffer {
    type Item = &'a PaintCommand;
    type IntoIter = std::slice::Iter<'a, PaintCommand>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Paint spans of a regular vertical scrollport, before fragment expansion.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollPaint {
    pub clip: usize,
    pub overlay: usize,
    pub close: usize,
    pub offset: f64,
}

/// Cloneable, backend-specific retained scene fragment used by Wabou widgets.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    tolerance: f64,
    pub(crate) scroll_paint: Option<ScrollPaint>,
    /// Recorded paint commands.
    pub commands: CommandBuffer,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            tolerance: 0.1,
            scroll_paint: None,
            commands: CommandBuffer::default(),
        }
    }
}

impl Scene {
    #[doc(hidden)]
    pub fn scroll_paint(&self) -> Option<ScrollPaint> {
        self.scroll_paint
    }

    /// Whether two retained snapshots share the immutable command storage.
    /// Retain the snapshot itself when caching: a bare pointer is not a version.
    pub fn shares_commands_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.commands.0, &other.commands.0)
    }

    /// Lookup hint for a snapshot held alive by the cache entry. Confirm by
    /// calling `shares_commands_with` before reusing backend resources.
    #[doc(hidden)]
    pub fn command_storage_address(&self) -> usize {
        Arc::as_ptr(&self.commands.0) as usize
    }

    /// Compare a retained render snapshot without visiting shared subtrees.
    #[doc(hidden)]
    pub fn matches_retained_commands(&self, other: &Self) -> bool {
        self.commands.matches_retained(&other.commands)
    }

    /// A sufficiently large run with no painter state of its own.
    #[doc(hidden)]
    pub fn is_plain_fill_run(&self) -> bool {
        let size = self.commands.expanded_size();
        size.commands >= 128 && size.leading_fills == size.commands && size.local_fills
    }

    #[doc(hidden)]
    pub fn is_local_fill_run(&self) -> bool {
        self.is_clipped_fill_run() || self.is_plain_fill_run()
    }

    /// A backend may replay this retained fragment directly at its current
    /// painter position. Its clips are balanced and it has no backdrop,
    /// erasure, images, or isolated compositing.
    #[doc(hidden)]
    pub fn is_clipped_fill_run(&self) -> bool {
        if !matches!(self.commands.first(), Some(PaintCommand::PushClip { .. }))
            || !matches!(self.commands.last(), Some(PaintCommand::PopLayer))
        {
            return false;
        }
        let size = self.commands.expanded_size();
        size.commands >= 128
            && size.local_fills
            && size.has_clip
            && size.scope_depth == 0
            && size.scope_floor == 0
    }

    /// Whether shaders, filters, or unclassified blends require conservative redraw.
    /// Retained fragments are inspected recursively; command equality alone does
    /// not prove that these effects are independent of external pixels or time.
    pub fn has_nonlocal_effects(&self) -> bool {
        self.commands.iter().any(|command| match command {
            PaintCommand::Fragment { scene, .. } => scene.has_nonlocal_effects(),
            PaintCommand::Shader { .. } => true,
            PaintCommand::PushLayer { filter, blend, .. } => {
                crate::damage::layer_requires_full_damage(*blend, filter.is_some())
            }
            _ => false,
        })
    }

    /// Create an empty scene fragment.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draw one backend-owned GPU image. Unsupported renderers return a typed
    /// error instead of silently omitting it.
    pub fn draw_external_surface(
        &mut self,
        surface: ExternalSurface,
        transform: Affine,
        alpha: f32,
    ) {
        self.commands.push(PaintCommand::ExternalSurface {
            surface,
            transform,
            alpha,
        });
    }

    /// Expand retained subtree references into the ordinary flat command stream.
    pub fn flattened(&self) -> Self {
        let mut flat = Self::with_tolerance(self.tolerance);
        self.flatten_into(&mut flat.commands, Affine::IDENTITY);
        flat
    }

    fn flatten_into(&self, output: &mut Vec<PaintCommand>, transform: Affine) {
        for command in self.commands.iter() {
            match command {
                PaintCommand::Fragment {
                    scene,
                    transform: local,
                } => scene.flatten_into(output, transform * *local),
                command if transform == Affine::IDENTITY => output.push(command.clone()),
                command => output.push(command.clone().transformed(transform)),
            }
        }
    }

    /// Create an empty scene with a path flattening tolerance.
    pub fn with_tolerance(tolerance: f64) -> Self {
        Self {
            tolerance,
            scroll_paint: None,
            commands: CommandBuffer::default(),
        }
    }

    /// Reveal a surface beneath this scene at the current point in paint order.
    pub fn erase(&mut self, transform: Affine, shape: &impl Shape, opacity: f32) {
        self.commands.push(PaintCommand::Erase {
            transform,
            shape: PaintShape::record(shape, self.tolerance),
            opacity,
        });
    }

    /// Record a fill whose compatible path and analytical primitive have
    /// already been resolved by the renderer. This avoids flattening an
    /// internal [`PaintShape`] into a second allocation through the generic
    /// [`Shape`] entry point.
    pub(crate) fn fill_paint_shape<'a>(
        &mut self,
        fill: Fill,
        transform: Affine,
        brush: impl Into<BrushRef<'a>>,
        brush_transform: Option<Affine>,
        shape: PaintShape,
    ) {
        self.commands.push(PaintCommand::Fill {
            fill,
            transform,
            brush: own_brush(brush.into()),
            brush_transform,
            shape,
        });
    }

    /// Fill a small path whose local pixels can be sampled under a transform.
    /// A brush transform is relative to the path, so the brush moves with it.
    pub fn fill_reusable_path<'a>(
        &mut self,
        transform: Affine,
        path: kurbo::BezPath,
        brush: impl Into<BrushRef<'a>>,
        brush_transform: Option<Affine>,
    ) {
        self.fill_paint_shape(
            Fill::NonZero,
            transform,
            brush,
            brush_transform,
            PaintShape::reusable_path(path),
        );
    }

    /// Fill a rounded rectangle without quantizing its device-space edges.
    pub fn fill_fractional_rounded_rect(
        &mut self,
        transform: Affine,
        rect: kurbo::RoundedRect,
        color: Color,
    ) {
        self.fill_paint_shape(
            Fill::NonZero,
            transform,
            color,
            None,
            PaintShape::fractional_rounded_rect(rect),
        );
    }

    /// Stroke a rounded rectangle without rounding the edges or stroke width.
    pub fn stroke_fractional_rounded_rect(
        &mut self,
        transform: Affine,
        rect: kurbo::RoundedRect,
        color: Color,
        width: f64,
    ) {
        self.stroke_paint_shape(
            &Stroke::new(width),
            transform,
            color,
            PaintShape::fractional_rounded_rect(rect),
        );
    }

    /// Preserve a circular arc as a centerline until the renderer strokes it.
    pub fn stroke_circular_arc(
        &mut self,
        transform: Affine,
        arc: kurbo::Arc,
        color: Color,
        width: f64,
        cap: kurbo::Cap,
    ) {
        if arc.radii.x == arc.radii.y {
            self.stroke_paint_shape(
                &Stroke::new(width).with_caps(cap),
                transform,
                color,
                PaintShape::circular_arc(arc),
            );
        } else {
            self.stroke(
                &Stroke::new(width).with_caps(cap),
                transform,
                color,
                None,
                &arc,
            );
        }
    }

    pub(crate) fn stroke_paint_shape(
        &mut self,
        style: &Stroke,
        transform: Affine,
        color: Color,
        shape: PaintShape,
    ) {
        self.commands.push(PaintCommand::Stroke {
            style: style.clone(),
            transform,
            brush: color.into(),
            brush_transform: None,
            shape,
        });
    }

    pub(crate) fn box_shadow(
        &mut self,
        transform: Affine,
        rect: Rect,
        brush: Color,
        profile: ShadowProfile,
        snap_to_pixels: bool,
    ) {
        self.commands.push(PaintCommand::BoxShadow {
            transform,
            rect,
            brush,
            radius: profile.radius,
            std_dev: profile.std_dev,
            corner_smoothing: profile.corner_smoothing,
            snap_to_pixels,
        });
    }
}

/// Geometry shared by outer and inset shadow replay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowProfile {
    /// Uniform caster or hole radius in logical pixels.
    pub radius: f64,
    /// Gaussian standard deviation in logical pixels.
    pub std_dev: f64,
    /// Continuous-corner blend in 0..=1. Fully rounded circles/capsules keep arcs.
    pub corner_smoothing: f32,
}

/// Minimal paint sink shared by Wabou scene construction and the Vello GPU replay.
pub trait PaintScene {
    /// Remove prior premultiplied color and alpha within this outline.
    fn erase(&mut self, transform: Affine, shape: &impl Shape, opacity: f32) {
        self.push_layer(
            BlendMode::new(peniko::Mix::Normal, peniko::Compose::DestOut),
            opacity,
            transform,
            &shape.bounding_box(),
            None,
            None,
        );
        self.fill(Fill::NonZero, transform, Color::WHITE, None, shape);
        self.pop_layer();
    }

    /// Remove every recorded operation.
    fn reset(&mut self);
    /// Push an isolated clipped layer.
    fn push_layer(
        &mut self,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        clip: &impl Shape,
        filter: Option<Arc<crate::filter::Filter>>,
        backdrop_filter: Option<Arc<crate::filter::Filter>>,
    );
    /// Push a clip-only scope.
    fn push_clip_layer(&mut self, transform: Affine, clip: &impl Shape);
    /// Pop the most recent layer or clip.
    fn pop_layer(&mut self);
    /// Stroke a shape.
    fn stroke<'a>(
        &mut self,
        style: &Stroke,
        transform: Affine,
        brush: impl Into<BrushRef<'a>>,
        brush_transform: Option<Affine>,
        shape: &impl Shape,
    );
    /// Fill a shape.
    fn fill<'a>(
        &mut self,
        fill: Fill,
        transform: Affine,
        brush: impl Into<BrushRef<'a>>,
        brush_transform: Option<Affine>,
        shape: &impl Shape,
    );
    /// Draw positioned glyphs.
    #[allow(clippy::too_many_arguments)]
    fn draw_glyphs<'a, 's: 'a>(
        &'s mut self,
        font: &'a FontData,
        font_size: f32,
        hint: bool,
        normalized_coords: &'a [NormalizedCoord],
        embolden: Vec2,
        style: impl Into<StyleRef<'a>>,
        brush: impl Into<BrushRef<'a>>,
        brush_alpha: f32,
        transform: Affine,
        glyph_transform: Option<Affine>,
        glyphs: impl Iterator<Item = Glyph> + Clone,
    );

    /// Draw positioned glyphs already collected for a command.
    ///
    /// The default delegates through [`Self::draw_glyphs`]; scenes that store
    /// the glyphs in the command move the buffer in without a second collect.
    #[allow(clippy::too_many_arguments)]
    fn draw_glyphs_vec<'a, 's: 'a>(
        &'s mut self,
        font: &'a FontData,
        font_size: f32,
        hint: bool,
        normalized_coords: &'a [NormalizedCoord],
        embolden: Vec2,
        style: impl Into<StyleRef<'a>>,
        brush: impl Into<BrushRef<'a>>,
        brush_alpha: f32,
        transform: Affine,
        glyph_transform: Option<Affine>,
        glyphs: Vec<Glyph>,
    ) {
        self.draw_glyphs(
            font,
            font_size,
            hint,
            normalized_coords,
            embolden,
            style,
            brush,
            brush_alpha,
            transform,
            glyph_transform,
            glyphs.into_iter(),
        )
    }
    /// Draw a continuous-corner blurred box shadow.
    fn draw_box_shadow(
        &mut self,
        transform: Affine,
        rect: Rect,
        brush: Color,
        radius: f64,
        std_dev: f64,
    ) {
        self.draw_box_shadow_profile(
            transform,
            rect,
            brush,
            ShadowProfile {
                radius,
                std_dev,
                corner_smoothing: 1.,
            },
        );
    }
    /// Paint the blurred complement of a continuous rounded hole inside bounds.
    fn draw_inset_box_shadow(
        &mut self,
        transform: Affine,
        bounds: Rect,
        hole: Rect,
        brush: Color,
        radius: f64,
        std_dev: f64,
    ) {
        self.draw_inset_box_shadow_profile(
            transform,
            bounds,
            hole,
            brush,
            ShadowProfile {
                radius,
                std_dev,
                corner_smoothing: 1.,
            },
        );
    }
    /// Draw a shadow using the authored continuous-corner profile.
    fn draw_box_shadow_profile(
        &mut self,
        transform: Affine,
        rect: Rect,
        brush: Color,
        profile: ShadowProfile,
    );
    /// Draw a clipped hole complement using the authored corner profile.
    fn draw_inset_box_shadow_profile(
        &mut self,
        transform: Affine,
        bounds: Rect,
        hole: Rect,
        brush: Color,
        profile: ShadowProfile,
    );
    /// Draw an image or SVG with grayscale sampling.
    fn draw_grayscale_picture(&mut self, source: PictureSource, transform: Affine) {
        self.draw_filtered_picture(source, transform, None, true);
    }
    /// Use the source alpha as a tint mask, optionally desaturating the result.
    fn draw_filtered_picture(
        &mut self,
        source: PictureSource,
        transform: Affine,
        tint: Option<Color>,
        grayscale: bool,
    );
    /// Draw a retained SVG document.
    fn draw_svg(&mut self, document: SvgDocument, transform: Affine);
    /// Draw a retained custom WGSL effect.
    fn draw_shader_effect(&mut self, effect: ShaderEffect, transform: Affine);
    /// Draw a backend-owned GPU surface.
    fn draw_external_surface(
        &mut self,
        _surface: ExternalSurface,
        _transform: Affine,
        _alpha: f32,
    ) {
        panic!("external GPU surface sent to an incompatible painter");
    }
    /// Native paragraph commands require a compatible host painter.
    fn draw_paragraph(
        &mut self,
        _request: Arc<crate::paragraph::ParagraphRequest>,
        _transform: Affine,
    ) {
        panic!("native paragraph sent to a non-native painter");
    }

    /// Append a reusable subtree. Ordinary painters may expand it immediately;
    /// the backend-neutral Scene retains it as one cheap command.
    fn append_cached_scene(&mut self, scene: Scene, transform: Affine) {
        self.append_scene(scene, transform);
    }

    /// Append a retained fragment under `transform`.
    fn append_scene(&mut self, scene: Scene, transform: Affine) {
        for command in scene.commands {
            match command {
                PaintCommand::Fragment {
                    scene: fragment,
                    transform: local,
                } => self.append_scene(fragment, transform * local),
                PaintCommand::Paragraph {
                    request,
                    transform: local,
                }
                | PaintCommand::MovingParagraph {
                    request,
                    transform: local,
                    ..
                } => self.draw_paragraph(request, transform * local),
                PaintCommand::PushLayer {
                    blend,
                    alpha,
                    transform: local,
                    clip,
                    filter,
                } => self.push_layer(blend, alpha, transform * local, &clip, filter, None),
                PaintCommand::PushClip {
                    transform: local,
                    clip,
                } => self.push_clip_layer(transform * local, &clip),
                PaintCommand::PopLayer => self.pop_layer(),
                PaintCommand::Stroke {
                    style,
                    transform: local,
                    brush,
                    brush_transform,
                    shape,
                } => self.stroke(&style, transform * local, &brush, brush_transform, &shape),
                PaintCommand::Fill {
                    fill,
                    transform: local,
                    brush,
                    brush_transform,
                    shape,
                } => self.fill(fill, transform * local, &brush, brush_transform, &shape),
                PaintCommand::Erase {
                    transform: local,
                    shape,
                    opacity,
                } => {
                    self.erase(transform * local, &shape, opacity);
                }
                PaintCommand::GlyphRun {
                    font,
                    font_size,
                    hint,
                    normalized_coords,
                    embolden,
                    style,
                    brush,
                    brush_alpha,
                    transform: local,
                    glyph_transform,
                    glyphs,
                } => self.draw_glyphs(
                    &font,
                    font_size,
                    hint,
                    &normalized_coords,
                    embolden,
                    &style,
                    &brush,
                    brush_alpha,
                    transform * local,
                    glyph_transform,
                    glyphs.iter().copied(),
                ),
                PaintCommand::BoxShadow {
                    transform: local,
                    rect,
                    brush,
                    radius,
                    std_dev,
                    corner_smoothing,
                    ..
                } => self.draw_box_shadow_profile(
                    transform * local,
                    rect,
                    brush,
                    ShadowProfile {
                        radius,
                        std_dev,
                        corner_smoothing,
                    },
                ),
                PaintCommand::InsetBoxShadow {
                    transform: local,
                    bounds,
                    hole,
                    brush,
                    radius,
                    std_dev,
                    corner_smoothing,
                } => {
                    self.draw_inset_box_shadow_profile(
                        transform * local,
                        bounds,
                        hole,
                        brush,
                        ShadowProfile {
                            radius,
                            std_dev,
                            corner_smoothing,
                        },
                    );
                }
                PaintCommand::FilteredPicture {
                    source,
                    tint,
                    grayscale,
                    transform: local,
                } => self.draw_filtered_picture(source, transform * local, tint, grayscale),
                PaintCommand::Svg {
                    document,
                    transform: local,
                } => self.draw_svg(document, transform * local),
                PaintCommand::Shader {
                    effect,
                    transform: local,
                } => self.draw_shader_effect(effect, transform * local),
                PaintCommand::ExternalSurface {
                    surface,
                    transform: local,
                    alpha,
                } => self.draw_external_surface(surface, transform * local, alpha),
            }
        }
    }

    /// Draw an image at its intrinsic size.
    fn draw_image(&mut self, image: ImageBrushRef<'_>, transform: Affine) {
        let bounds = Rect::new(
            0.0,
            0.0,
            f64::from(image.image.width),
            f64::from(image.image.height),
        );
        self.fill(Fill::NonZero, transform, image, None, &bounds);
    }
}

fn own_brush(brush: BrushRef<'_>) -> Brush {
    match brush {
        BrushRef::Solid(color) => Brush::Solid(color),
        BrushRef::Gradient(gradient) => Brush::Gradient(gradient.clone()),
        BrushRef::Image(image) => Brush::Image(image.to_owned()),
    }
}

impl PaintScene for Scene {
    fn erase(&mut self, transform: Affine, shape: &impl Shape, opacity: f32) {
        Scene::erase(self, transform, shape, opacity);
    }

    fn draw_paragraph(
        &mut self,
        request: Arc<crate::paragraph::ParagraphRequest>,
        transform: Affine,
    ) {
        self.commands
            .push(PaintCommand::Paragraph { request, transform });
    }
    fn reset(&mut self) {
        self.commands.clear();
        self.scroll_paint = None;
    }

    fn push_layer(
        &mut self,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        clip: &impl Shape,
        filter: Option<Arc<crate::filter::Filter>>,
        _backdrop_filter: Option<Arc<crate::filter::Filter>>,
    ) {
        self.commands.push(PaintCommand::PushLayer {
            blend: blend.into(),
            alpha,
            transform,
            clip: PaintShape::record(clip, self.tolerance),
            filter,
        });
    }

    fn push_clip_layer(&mut self, transform: Affine, clip: &impl Shape) {
        self.commands.push(PaintCommand::PushClip {
            transform,
            clip: PaintShape::record(clip, self.tolerance),
        });
    }

    fn pop_layer(&mut self) {
        self.commands.push(PaintCommand::PopLayer);
    }

    fn stroke<'a>(
        &mut self,
        style: &Stroke,
        transform: Affine,
        brush: impl Into<BrushRef<'a>>,
        brush_transform: Option<Affine>,
        shape: &impl Shape,
    ) {
        self.commands.push(PaintCommand::Stroke {
            style: style.clone(),
            transform,
            brush: own_brush(brush.into()),
            brush_transform,
            shape: PaintShape::record(shape, self.tolerance),
        });
    }

    fn fill<'a>(
        &mut self,
        fill: Fill,
        transform: Affine,
        brush: impl Into<BrushRef<'a>>,
        brush_transform: Option<Affine>,
        shape: &impl Shape,
    ) {
        self.commands.push(PaintCommand::Fill {
            fill,
            transform,
            brush: own_brush(brush.into()),
            brush_transform,
            shape: PaintShape::record(shape, self.tolerance),
        });
    }

    fn draw_glyphs<'a, 's: 'a>(
        &'s mut self,
        font: &'a FontData,
        font_size: f32,
        hint: bool,
        normalized_coords: &'a [NormalizedCoord],
        embolden: Vec2,
        style: impl Into<StyleRef<'a>>,
        brush: impl Into<BrushRef<'a>>,
        brush_alpha: f32,
        transform: Affine,
        glyph_transform: Option<Affine>,
        glyphs: impl Iterator<Item = Glyph> + Clone,
    ) {
        self.draw_glyphs_vec(
            font,
            font_size,
            hint,
            normalized_coords,
            embolden,
            style,
            brush,
            brush_alpha,
            transform,
            glyph_transform,
            glyphs.collect(),
        );
    }
    fn draw_glyphs_vec<'a, 's: 'a>(
        &'s mut self,
        font: &'a FontData,
        font_size: f32,
        hint: bool,
        normalized_coords: &'a [NormalizedCoord],
        embolden: Vec2,
        style: impl Into<StyleRef<'a>>,
        brush: impl Into<BrushRef<'a>>,
        brush_alpha: f32,
        transform: Affine,
        glyph_transform: Option<Affine>,
        glyphs: Vec<Glyph>,
    ) {
        self.commands.push(PaintCommand::GlyphRun {
            font: font.clone(),
            font_size,
            hint,
            normalized_coords: Arc::from(normalized_coords),
            embolden,
            style: style.into().to_owned(),
            brush: own_brush(brush.into()),
            brush_alpha,
            transform,
            glyph_transform,
            glyphs: glyphs.into(),
        });
    }

    fn draw_box_shadow_profile(
        &mut self,
        transform: Affine,
        rect: Rect,
        brush: Color,
        profile: ShadowProfile,
    ) {
        self.box_shadow(transform, rect, brush, profile, true);
    }
    fn draw_inset_box_shadow_profile(
        &mut self,
        transform: Affine,
        bounds: Rect,
        hole: Rect,
        brush: Color,
        profile: ShadowProfile,
    ) {
        self.commands.push(PaintCommand::InsetBoxShadow {
            transform,
            bounds,
            hole,
            brush,
            radius: profile.radius,
            std_dev: profile.std_dev,
            corner_smoothing: profile.corner_smoothing,
        });
    }

    fn draw_filtered_picture(
        &mut self,
        source: PictureSource,
        transform: Affine,
        tint: Option<Color>,
        grayscale: bool,
    ) {
        self.commands.push(PaintCommand::FilteredPicture {
            source,
            transform,
            tint,
            grayscale,
        });
    }

    fn draw_svg(&mut self, document: SvgDocument, transform: Affine) {
        self.commands.push(PaintCommand::Svg {
            document,
            transform,
        });
    }

    fn append_scene(&mut self, scene: Scene, transform: Affine) {
        for command in scene.commands {
            match command {
                PaintCommand::Fragment {
                    scene: fragment,
                    transform: local,
                } => self.append_scene(fragment, transform * local),
                command => self.commands.push(command.transformed(transform)),
            }
        }
    }

    fn append_cached_scene(&mut self, scene: Scene, transform: Affine) {
        if !scene.commands.is_empty() {
            self.commands
                .push(PaintCommand::Fragment { scene, transform });
        }
    }

    fn draw_shader_effect(&mut self, effect: ShaderEffect, transform: Affine) {
        self.commands
            .push(PaintCommand::Shader { effect, transform });
    }

    fn draw_external_surface(&mut self, surface: ExternalSurface, transform: Affine, alpha: f32) {
        Scene::draw_external_surface(self, surface, transform, alpha);
    }
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;
    #[test]
    fn shadow_convenience_methods_follow_the_continuous_default() {
        let mut scene = Scene::new();
        scene.draw_box_shadow(
            Affine::IDENTITY,
            Rect::new(0., 0., 40., 24.),
            Color::BLACK,
            6.,
            2.,
        );
        scene.draw_inset_box_shadow(
            Affine::IDENTITY,
            Rect::new(0., 0., 40., 24.),
            Rect::new(2., 2., 38., 22.),
            Color::BLACK,
            4.,
            2.,
        );
        assert!(matches!(
            scene.commands[0],
            PaintCommand::BoxShadow {
                corner_smoothing: 1.,
                ..
            }
        ));
        assert!(matches!(
            scene.commands[1],
            PaintCommand::InsetBoxShadow {
                corner_smoothing: 1.,
                ..
            }
        ));
    }
    #[test]
    fn cloned_scenes_share_commands_and_mutation_preserves_the_snapshot() {
        let mut scene = Scene::new();
        scene.commands.push(PaintCommand::PopLayer);
        let snapshot = scene.clone();
        assert_eq!(scene.commands.as_ptr(), snapshot.commands.as_ptr());
        scene.commands.push(PaintCommand::PopLayer);
        assert_eq!(snapshot.commands.len(), 1);
        assert_eq!(scene.commands.len(), 2);
        assert_ne!(scene.commands.as_ptr(), snapshot.commands.as_ptr());
        let moved: Vec<_> = snapshot.commands.into_iter().collect();
        assert_eq!(moved.len(), 1);
    }
    #[test]
    fn resetting_a_shared_scene_discards_commands_without_copying_them() {
        let mut scene = Scene::new();
        scene.commands.reserve(4096);
        scene.commands.push(PaintCommand::PopLayer);
        let snapshot = scene.clone();
        scene.reset();
        assert!(scene.commands.is_empty());
        assert_eq!(scene.commands.capacity(), 0);
        assert_eq!(snapshot.commands.len(), 1);
        assert!(snapshot.commands.capacity() >= 4096);
        // Consuming one of two snapshots must preserve the other.
        let another = snapshot.clone();
        assert_eq!(snapshot.commands.into_iter().count(), 1);
        assert_eq!(another.commands.len(), 1);
    }

    #[test]
    fn flattening_shared_fragments_preserves_order_and_composes_transforms() {
        let rect = Rect::new(0., 0., 12., 8.);
        let mut leaf = Scene::new();
        leaf.fill(Fill::NonZero, Affine::IDENTITY, Color::WHITE, None, &rect);

        let mut group = Scene::new();
        group.append_cached_scene(leaf.clone(), Affine::translate((3., 4.)));
        let mut scene = Scene::new();
        scene.append_cached_scene(leaf.clone(), Affine::IDENTITY);
        scene.append_cached_scene(group, Affine::scale(2.));
        scene.append_cached_scene(leaf, Affine::translate((7., 8.)));

        let mut expected = Scene::new();
        expected.append_scene(scene.clone(), Affine::IDENTITY);
        assert_eq!(scene.flattened(), expected);
        assert!(
            scene
                .commands
                .iter()
                .all(|op| matches!(op, PaintCommand::Fragment { .. }))
        );
    }
}
