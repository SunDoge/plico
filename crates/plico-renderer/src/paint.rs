//! Retained 2D operations replayed by the renderer.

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
    /// Begin an isolated layer.
    PushLayer {
        /// Compositing mode.
        blend: BlendMode,
        /// Layer opacity.
        alpha: f32,
        /// Clip transform.
        transform: Affine,
        /// Optional outline. Without one the group inherits the current clip.
        clip: Option<PaintShape>,
        /// Optional Gaussian filter applied to this layer.
        filter: Option<crate::filter::GaussianBlur>,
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
        /// Face and radius removed from an outer shadow, in local coordinates.
        cast: Option<(Rect, f64)>,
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
        self.apply_transform(parent);
        self
    }

    fn transformed_with_text_motion(self, parent: Affine, motion: kurbo::Vec2) -> Self {
        let mut command = self.transformed(parent);
        if motion != kurbo::Vec2::ZERO {
            match command {
                Self::Paragraph { request, transform } if !request.raster_unhinted => {
                    command = Self::MovingParagraph {
                        request,
                        transform,
                        offset: [motion.x, motion.y],
                    };
                }
                Self::MovingParagraph { ref mut offset, .. } => {
                    offset[0] += motion.x;
                    offset[1] += motion.y;
                }
                _ => {}
            }
        }
        command
    }

    fn apply_transform(&mut self, parent: Affine) {
        if let Self::MovingParagraph { offset, .. } = self {
            let [a, b, c, d, _, _] = parent.as_coeffs();
            let [x, y] = *offset;
            *offset = [a * x + c * y, b * x + d * y];
        }
        let transform = match self {
            Self::Fragment { transform, .. }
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
            Self::PushLayer {
                clip: None,
                filter: None,
                ..
            }
            | Self::PopLayer => return,
            Self::PushLayer { transform, .. } => transform,
        };
        *transform = parent * *transform;
    }
}

/// Copy-on-write command storage: immutable scene snapshots share their commands.
#[derive(Clone, Debug, Default)]
pub struct CommandBuffer(Arc<CommandStorage>);

#[derive(Clone, Debug, Default)]
struct CommandStorage {
    commands: Vec<PaintCommand>,
    expanded: std::sync::OnceLock<ExpandedSize>,
    local_ink: Option<Rect>,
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
            storage.local_ink = None;
        } else {
            self.0 = Arc::default();
        }
    }

    fn expanded_size(&self) -> ExpandedSize {
        *self.0.expanded.get_or_init(|| {
            let mut size = ExpandedSize {
                local_draws: true,
                ..Default::default()
            };
            for command in self.iter() {
                let next = match command {
                    PaintCommand::Fragment { scene, .. } => scene.commands.expanded_size(),
                    PaintCommand::Fill { brush, .. } => ExpandedSize {
                        commands: 1,
                        leading_fills: 1,
                        local_draws: matches!(brush, Brush::Solid(_) | Brush::Image(_)),
                        has_image_fill: matches!(brush, Brush::Image(_)),
                        ..Default::default()
                    },
                    PaintCommand::Svg { .. }
                    | PaintCommand::FilteredPicture {
                        source:
                            PictureSource::Bitmap(_)
                            | PictureSource::Svg(_)
                            | PictureSource::RotatedSvg(..),
                        ..
                    } => ExpandedSize {
                        commands: 1,
                        local_draws: true,
                        ..Default::default()
                    },
                    PaintCommand::PushClip { .. } => ExpandedSize {
                        commands: 1,
                        local_draws: true,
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
                        local_draws: true,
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
                size.local_draws &= next.local_draws;
                size.has_clip |= next.has_clip;
                size.has_image_fill |= next.has_image_fill;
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
                ) => ta == tb && a.matches_retained_commands(b),
                _ => a == b,
            })
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ExpandedSize {
    commands: usize,
    leading_fills: usize,
    local_draws: bool,
    has_clip: bool,
    has_image_fill: bool,
    scope_depth: i64,
    scope_floor: i64,
}

impl From<Vec<PaintCommand>> for CommandBuffer {
    fn from(commands: Vec<PaintCommand>) -> Self {
        Self(Arc::new(CommandStorage {
            commands,
            expanded: Default::default(),
            local_ink: None,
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
        storage.local_ink = None;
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

/// Paint spans of a regular scrollport, before fragment expansion.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollPaint {
    pub clip: usize,
    pub overlay: usize,
    /// First horizontal scrollbar command. Vertical commands precede it.
    pub horizontal_overlay: usize,
    pub close: usize,
    pub offset: [f64; 2],
}

/// Cloneable, backend-specific retained scene fragment used by Wabou widgets.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    tolerance: f64,
    pub(crate) scroll_paint: Option<ScrollPaint>,
    text_motion: kurbo::Vec2,
    /// Recorded paint commands.
    pub commands: CommandBuffer,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            tolerance: 0.1,
            scroll_paint: None,
            text_motion: kurbo::Vec2::ZERO,
            commands: CommandBuffer::default(),
        }
    }
}

impl Scene {
    /// Declare conservative ink bounds for a framework widget fragment.
    /// Bounds include shadows and all antialiasing support in local coordinates.
    /// Mutating the command buffer discards the declaration.
    #[doc(hidden)]
    pub fn with_local_ink_bounds(mut self, bounds: Rect) -> Self {
        Arc::make_mut(&mut self.commands.0).local_ink =
            (bounds.is_finite() && bounds.width() > 0. && bounds.height() > 0.).then_some(bounds);
        self
    }

    pub(crate) fn local_ink_bounds(&self) -> Option<Rect> {
        self.commands.0.local_ink
    }

    #[doc(hidden)]
    pub fn scroll_paint(&self) -> Option<ScrollPaint> {
        self.scroll_paint
    }

    /// Record the moving body and fixed scrollbar spans in this local fragment.
    #[doc(hidden)]
    pub fn mark_scroll_paint(&mut self, paint: ScrollPaint) {
        self.scroll_paint = Some(paint);
    }

    /// Translate a retained fragment's native text while sampling glyph coverage
    /// at the original position. The displacement is in fragment-local pixels.
    #[doc(hidden)]
    pub fn with_text_motion(mut self, offset: kurbo::Vec2) -> Self {
        self.text_motion = offset;
        self
    }

    fn accumulated_text_motion(&self, output: Affine, inherited: kurbo::Vec2) -> kurbo::Vec2 {
        if self.text_motion == kurbo::Vec2::ZERO {
            return inherited;
        }
        let [a, b, c, d, _, _] = output.as_coeffs();
        inherited
            + kurbo::Vec2::new(
                a * self.text_motion.x + c * self.text_motion.y,
                b * self.text_motion.x + d * self.text_motion.y,
            )
    }

    /// Project a single marked scrollport into output coordinates for a pixel-copy proof.
    /// Leave the retained command stream available for ordinary replay.
    #[doc(hidden)]
    pub fn project_scroll_paint(&self) -> Option<Self> {
        if !self.has_scroll_paint() {
            return None;
        }
        let mut output = Self::with_tolerance(self.tolerance);
        let mut commands = Vec::with_capacity(self.expanded_command_count());
        self.project_scroll_commands(
            Affine::IDENTITY,
            kurbo::Vec2::ZERO,
            &mut commands,
            &mut output.scroll_paint,
        )?;
        output.commands = commands.into();
        output.scroll_paint?;
        Some(output)
    }

    fn has_scroll_paint(&self) -> bool {
        self.scroll_paint.is_some()
            || self.commands.iter().any(|command| {
                matches!(command, PaintCommand::Fragment { scene, .. } if scene.has_scroll_paint())
            })
    }

    fn project_scroll_commands(
        &self,
        transform: Affine,
        inherited_motion: kurbo::Vec2,
        output: &mut Vec<PaintCommand>,
        projected: &mut Option<ScrollPaint>,
    ) -> Option<()> {
        let motion = self.accumulated_text_motion(transform, inherited_motion);
        let mut markers = [usize::MAX; 4];
        if let Some(paint) = self.scroll_paint {
            if projected.is_some() {
                return None;
            }
            markers = [
                paint.clip,
                paint.overlay,
                paint.horizontal_overlay,
                paint.close,
            ];
            let [a, b, c, d, _, _] = transform.as_coeffs();
            if b != 0. || c != 0. || !a.is_finite() || !d.is_finite() || a <= 0. || d <= 0. {
                return None;
            }
            let [x, y] = paint.offset;
            *projected = Some(ScrollPaint {
                offset: [a * x, d * y],
                ..paint
            });
        }

        let mut indices = [usize::MAX; 4];
        for (index, command) in self.commands.iter().enumerate() {
            for (marker, projected) in markers.into_iter().zip(&mut indices) {
                if index == marker {
                    *projected = output.len();
                }
            }
            match command {
                PaintCommand::Fragment {
                    scene,
                    transform: local,
                } => {
                    scene.project_scroll_commands(transform * *local, motion, output, projected)?;
                }
                command => output.push(
                    command
                        .clone()
                        .transformed_with_text_motion(transform, motion),
                ),
            }
        }
        if self.scroll_paint.is_some() {
            let [clip, overlay, horizontal_overlay, close] = indices;
            if close == usize::MAX
                || !(clip < overlay && overlay <= horizontal_overlay && horizontal_overlay <= close)
            {
                return None;
            }
            let hint = projected.as_mut()?;
            (hint.clip, hint.overlay, hint.horizontal_overlay, hint.close) =
                (clip, overlay, horizontal_overlay, close);
        }
        Some(())
    }

    /// Number of commands after expanding all retained fragments.
    #[doc(hidden)]
    pub fn expanded_command_count(&self) -> usize {
        self.commands.expanded_size().commands
    }

    /// Whether two snapshots share command storage and the same text displacement.
    /// Retain the snapshot itself when caching: a bare pointer is not a version.
    pub fn shares_commands_with(&self, other: &Self) -> bool {
        self.text_motion == other.text_motion && Arc::ptr_eq(&self.commands.0, &other.commands.0)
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
        self.text_motion == other.text_motion && self.commands.matches_retained(&other.commands)
    }

    /// A sufficiently large run with no painter state of its own.
    #[doc(hidden)]
    pub fn is_plain_fill_run(&self) -> bool {
        let size = self.commands.expanded_size();
        size.commands >= 128
            && size.leading_fills == size.commands
            && size.local_draws
            && !size.has_image_fill
    }

    #[doc(hidden)]
    pub fn is_unclipped_replay_run(&self) -> bool {
        let size = self.commands.expanded_size();
        size.commands >= 128
            && size.local_draws
            && !size.has_clip
            && size.scope_depth == 0
            && size.scope_floor == 0
    }

    #[doc(hidden)]
    pub fn is_local_replay_run(&self) -> bool {
        self.is_clipped_replay_run() || self.is_unclipped_replay_run()
    }

    /// A backend may replay this retained fragment directly at its current
    /// painter position. Its clips are balanced and it has no backdrop,
    /// erasure, live textures, or isolated compositing.
    #[doc(hidden)]
    pub fn is_clipped_replay_run(&self) -> bool {
        if !matches!(self.commands.first(), Some(PaintCommand::PushClip { .. }))
            || !matches!(self.commands.last(), Some(PaintCommand::PopLayer))
        {
            return false;
        }
        let size = self.commands.expanded_size();
        size.commands >= 128
            && size.local_draws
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
        let mut commands = Vec::with_capacity(self.commands.expanded_size().commands);
        self.expand_commands(&mut commands, Affine::IDENTITY, kurbo::Vec2::ZERO);
        Self {
            tolerance: self.tolerance,
            commands: commands.into(),
            scroll_paint: None,
            text_motion: kurbo::Vec2::ZERO,
        }
    }

    fn expand_commands(
        &self,
        output: &mut Vec<PaintCommand>,
        transform: Affine,
        inherited_motion: kurbo::Vec2,
    ) {
        let motion = self.accumulated_text_motion(transform, inherited_motion);
        for command in &self.commands {
            match command {
                PaintCommand::Fragment {
                    scene,
                    transform: local,
                } => scene.expand_commands(output, transform * *local, motion),
                command if transform == Affine::IDENTITY && motion == kurbo::Vec2::ZERO => {
                    output.push(command.clone());
                }
                command => {
                    output.push(
                        command
                            .clone()
                            .transformed_with_text_motion(transform, motion),
                    );
                }
            }
        }
    }

    /// Create an empty scene with a path flattening tolerance.
    pub fn with_tolerance(tolerance: f64) -> Self {
        Self {
            tolerance,
            scroll_paint: None,
            text_motion: kurbo::Vec2::ZERO,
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
            cast: None,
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

fn own_brush(brush: BrushRef<'_>) -> Brush {
    match brush {
        BrushRef::Solid(color) => Brush::Solid(color),
        BrushRef::Gradient(gradient) => Brush::Gradient(gradient.clone()),
        BrushRef::Image(image) => Brush::Image(image.to_owned()),
    }
}

impl Scene {
    /// Draw a continuous-corner blurred box shadow.
    pub fn draw_box_shadow(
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
    pub fn draw_inset_box_shadow(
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

    /// Draw an image or SVG with grayscale sampling.
    pub fn draw_grayscale_picture(&mut self, source: PictureSource, transform: Affine) {
        self.draw_filtered_picture(source, transform, None, true);
    }

    /// Draw an image at its intrinsic size.
    pub fn draw_image(&mut self, image: ImageBrushRef<'_>, transform: Affine) {
        let bounds = Rect::new(
            0.0,
            0.0,
            f64::from(image.image.width),
            f64::from(image.image.height),
        );
        self.fill(Fill::NonZero, transform, image, None, &bounds);
    }

    /// Record a paragraph for the host-native text provider.
    pub fn draw_paragraph(
        &mut self,
        request: Arc<crate::paragraph::ParagraphRequest>,
        transform: Affine,
    ) {
        self.commands
            .push(PaintCommand::Paragraph { request, transform });
    }
    /// Decorate the retained native layout without reshaping text. Selection
    /// geometry splits a logical range at line wraps and bidi boundaries.
    pub fn draw_strikethroughs(
        &mut self,
        request: &crate::paragraph::ParagraphRequest,
        layout: &dyn crate::paragraph::NativeParagraph,
        transform: Affine,
    ) {
        request.visit_strikethroughs(layout, &mut |[x0, y0, x1, y1], [r, g, b, a]| {
            let rect = Rect::new(x0.into(), y0.into(), x1.into(), y1.into());
            self.fill(
                Fill::NonZero,
                transform,
                Color::from_rgba8(r, g, b, a),
                None,
                &rect,
            );
        });
    }

    /// Remove every recorded operation.
    pub fn reset(&mut self) {
        self.commands.clear();
        self.scroll_paint = None;
        self.text_motion = kurbo::Vec2::ZERO;
    }

    /// Push an isolated clipped layer.
    pub fn push_layer(
        &mut self,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        clip: &impl Shape,
        filter: Option<crate::filter::GaussianBlur>,
    ) {
        self.commands.push(PaintCommand::PushLayer {
            blend: blend.into(),
            alpha,
            transform,
            clip: Some(PaintShape::record(clip, self.tolerance)),
            filter,
        });
    }

    /// Composite a group at the given opacity using the current output clip.
    pub fn push_opacity_layer(&mut self, alpha: f32) {
        self.commands.push(PaintCommand::PushLayer {
            blend: BlendMode::default(),
            alpha,
            transform: Affine::IDENTITY,
            clip: None,
            filter: None,
        });
    }

    /// Composite a filtered group using the inherited output clip.
    pub fn push_filtered_layer(
        &mut self,
        alpha: f32,
        transform: Affine,
        filter: crate::filter::GaussianBlur,
    ) {
        self.commands.push(PaintCommand::PushLayer {
            blend: BlendMode::default(),
            alpha,
            transform,
            clip: None,
            filter: Some(filter),
        });
    }

    /// Push a clip-only scope.
    pub fn push_clip_layer(&mut self, transform: Affine, clip: &impl Shape) {
        self.push_clip_shape(transform, PaintShape::record(clip, self.tolerance));
    }

    pub(crate) fn push_clip_shape(&mut self, transform: Affine, clip: PaintShape) {
        self.commands
            .push(PaintCommand::PushClip { transform, clip });
    }

    /// Pop the most recent layer or clip.
    pub fn pop_layer(&mut self) {
        self.commands.push(PaintCommand::PopLayer);
    }

    /// Stroke a shape.
    pub fn stroke<'a>(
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

    /// Fill a shape.
    pub fn fill<'a>(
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

    /// Draw positioned glyphs.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_glyphs<'a, 's: 'a>(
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
    /// Record positioned glyphs without collecting them a second time.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_glyphs_vec<'a, 's: 'a>(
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

    /// Draw a shadow using the authored continuous-corner profile.
    pub fn draw_box_shadow_profile(
        &mut self,
        transform: Affine,
        rect: Rect,
        brush: Color,
        profile: ShadowProfile,
    ) {
        self.box_shadow(transform, rect, brush, profile, true);
    }
    /// Draw a clipped hole complement using the authored corner profile.
    pub fn draw_inset_box_shadow_profile(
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

    /// Use the source alpha as a tint mask, optionally desaturating the result.
    pub fn draw_filtered_picture(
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

    /// Draw a retained SVG document.
    pub fn draw_svg(&mut self, document: SvgDocument, transform: Affine) {
        self.commands.push(PaintCommand::Svg {
            document,
            transform,
        });
    }

    /// Append a retained fragment under `transform`.
    pub fn append_scene(&mut self, scene: Scene, transform: Affine) {
        if scene.text_motion != kurbo::Vec2::ZERO || Arc::strong_count(&scene.commands.0) != 1 {
            scene.expand_commands(&mut self.commands, transform, kurbo::Vec2::ZERO);
            return;
        }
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

    /// Retain a reusable subtree as one command.
    pub fn append_cached_scene(&mut self, scene: Scene, transform: Affine) {
        if !scene.commands.is_empty() {
            self.commands
                .push(PaintCommand::Fragment { scene, transform });
        }
    }

    /// Draw a retained custom WGSL effect.
    pub fn draw_shader_effect(&mut self, effect: ShaderEffect, transform: Affine) {
        self.commands
            .push(PaintCommand::Shader { effect, transform });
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
        for transform in [
            Affine::IDENTITY,
            Affine::translate((6., 8.)) * Affine::scale(2.),
            Affine::translate((7., 8.)),
        ] {
            expected.fill(Fill::NonZero, transform, Color::WHITE, None, &rect);
        }
        assert_eq!(scene.flattened(), expected);
        let mut appended = Scene::new();
        appended.append_scene(scene.clone(), Affine::IDENTITY);
        assert_eq!(appended, expected);
        assert!(
            scene
                .commands
                .iter()
                .all(|op| matches!(op, PaintCommand::Fragment { .. }))
        );
        let mut owned = Scene::new();
        owned.append_scene(scene, Affine::IDENTITY);
        assert_eq!(owned, expected);
    }
}
