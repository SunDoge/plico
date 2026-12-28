//! Retained 2D operations replayed by the renderer.

use std::{borrow::Cow, ops::ControlFlow, sync::Arc};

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

    plico::field_getters! {
        const (&self);
        /// Returns the stable identity assigned by the producer.
        id: u64,
        /// Returns the producer-defined content revision.
        revision: u64,
        /// Returns the surface dimensions in physical pixels.
        dimensions: [u32; 2],
        /// Returns the renderer backend that owns this surface.
        backend: &'static str,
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

/// Parsed SVG content retained independently of the viewport.
#[derive(Clone)]
pub struct SvgDocument(
    pub Arc<usvg::Tree>,
    #[cfg(feature = "svg-raster")] SvgRasterizer,
);

#[cfg(feature = "svg-raster")]
type SvgRasterizer =
    fn(&usvg::Tree, resvg::tiny_skia::Transform, &mut resvg::tiny_skia::PixmapMut<'_>);

impl SvgDocument {
    /// Choose a rasterizer from the normalized filter graph at construction.
    /// Generic scene replay only invokes the bound function on cache misses.
    pub fn new(tree: Arc<usvg::Tree>) -> Self {
        #[cfg(feature = "svg-raster")]
        if crate::svg::raster::supports(&tree) {
            return Self(tree, crate::svg::raster::render);
        }
        Self::unfiltered(tree)
    }

    /// For generators known to emit filter-free artwork. Bypassing filter
    /// analysis lets the linker discard the coverage rasterizer. Use
    /// [Self::new] for arbitrary SVG.
    pub fn unfiltered(tree: Arc<usvg::Tree>) -> Self {
        Self(
            tree,
            #[cfg(feature = "svg-raster")]
            resvg::render,
        )
    }

    /// Rasterize a cache miss into the backend's destination.
    #[cfg(feature = "svg-raster")]
    pub fn render(
        &self,
        transform: resvg::tiny_skia::Transform,
        pixels: &mut resvg::tiny_skia::PixmapMut<'_>,
    ) {
        (self.1)(&self.0, transform, pixels);
    }
}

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
    /// Continuous rotation in sixteenths of a degree. May sample a shared upright raster.
    SpinningSvg(SvgDocument, u16),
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
        /// Presentation displacement in output coordinates. Rasterize at the
        /// resting glyph phase, then translate the resulting image.
        offset: [f64; 2],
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
    /// Blur a rounded caster, or paint the complement of a blurred hole.
    BoxShadow {
        transform: Affine,
        rect: Rect,
        brush: Color,
        profile: ShadowProfile,
        kind: ShadowKind,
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
    /// Compare recorded output without descending into shared fragments.
    /// Flattening tolerance only affects recording, not already recorded shapes.
    pub(crate) fn matches_retained(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Fragment {
                    scene: a,
                    transform: ta,
                },
                Self::Fragment {
                    scene: b,
                    transform: tb,
                },
            ) => ta == tb && a.matches_retained_commands(b),
            _ => self == other,
        }
    }

    fn transformed(mut self, parent: Affine) -> Self {
        self.apply_transform(parent);
        self
    }

    fn projected(&self, transform: Affine, motion: Vec2) -> Cow<'_, Self> {
        if transform == Affine::IDENTITY && motion == Vec2::ZERO {
            Cow::Borrowed(self)
        } else {
            Cow::Owned(self.clone().transformed_with_text_motion(transform, motion))
        }
    }

    fn transformed_with_text_motion(self, parent: Affine, motion: Vec2) -> Self {
        let mut command = self.transformed(parent);
        if motion != Vec2::ZERO {
            match command {
                Self::Paragraph { request, transform } if !request.raster_unhinted => {
                    command = Self::MovingParagraph {
                        request,
                        transform,
                        offset: [motion.x, motion.y],
                    };
                }
                Self::MovingParagraph { ref mut offset, .. }
                | Self::GlyphRun { ref mut offset, .. } => {
                    offset[0] += motion.x;
                    offset[1] += motion.y;
                }
                _ => {}
            }
        }
        command
    }

    fn apply_transform(&mut self, parent: Affine) {
        if let Self::MovingParagraph { offset, .. } | Self::GlyphRun { offset, .. } = self {
            let [a, b, c, d, _, _] = parent.as_coeffs();
            let [x, y] = *offset;
            *offset = [a * x + c * y, b * x + d * y];
        }
        let transform = match self {
            Self::PushLayer {
                clip: None,
                filter: None,
                ..
            }
            | Self::PopLayer => return,
            Self::Fragment { transform, .. }
            | Self::PushClip { transform, .. }
            | Self::Stroke { transform, .. }
            | Self::Fill { transform, .. }
            | Self::Erase { transform, .. }
            | Self::GlyphRun { transform, .. }
            | Self::BoxShadow { transform, .. }
            | Self::FilteredPicture { transform, .. }
            | Self::Svg { transform, .. }
            | Self::Shader { transform, .. }
            | Self::ExternalSurface { transform, .. }
            | Self::Paragraph { transform, .. }
            | Self::MovingParagraph { transform, .. }
            | Self::PushLayer { transform, .. } => transform,
        };
        *transform = parent * *transform;
    }
}

/// Copy-on-write command storage: immutable scene snapshots share their commands.
#[derive(Clone, Debug, Default)]
pub struct CommandBuffer(Arc<CommandStorage>);

#[derive(Clone, Debug, Default)]
struct CommandStorage {
    ink: std::sync::OnceLock<ink::Ink>,
    commands: Vec<PaintCommand>,
    expanded: std::sync::OnceLock<ExpandedSize>,
}

impl PartialEq for CommandBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.0.commands == other.0.commands
    }
}

mod ink;
#[doc(hidden)]
pub mod prepared;

impl CommandBuffer {
    /// Match a top-level command without entering nested scenes. For expanded
    /// traversal, use [`Scene::any_command`].
    pub fn any_command(&self, matches: impl FnMut(&PaintCommand) -> bool) -> bool {
        self.iter().any(matches)
    }

    /// Discard shared commands without copying them first. Unique buffers keep capacity.
    pub fn clear(&mut self) {
        if let Some(storage) = Arc::get_mut(&mut self.0) {
            storage.commands.clear();
            storage.expanded.take();
            storage.ink.take();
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
                    PaintCommand::Fragment { scene, .. } => {
                        size.has_fragments = true;
                        scene.commands.expanded_size()
                    }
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
                            | PictureSource::RotatedSvg(..)
                            | PictureSource::SpinningSvg(..),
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
        self.len() == other.len() && self.iter().zip(other).all(|(a, b)| a.matches_retained(b))
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ExpandedSize {
    commands: usize,
    leading_fills: usize,
    local_draws: bool,
    has_clip: bool,
    has_image_fill: bool,
    has_fragments: bool,
    scope_depth: i64,
    scope_floor: i64,
}

impl From<Vec<PaintCommand>> for CommandBuffer {
    fn from(commands: Vec<PaintCommand>) -> Self {
        Self(Arc::new(CommandStorage {
            commands,
            ..Default::default()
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
        storage.ink.take();
        &mut storage.commands
    }
}
impl IntoIterator for CommandBuffer {
    type Item = PaintCommand;
    type IntoIter = std::vec::IntoIter<PaintCommand>;
    fn into_iter(self) -> Self::IntoIter {
        Arc::try_unwrap(self.0)
            .map_or_else(
                |storage| storage.commands.clone(),
                |storage| storage.commands,
            )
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

/// Compositing properties shared by clipped and inherited-clip layers.
/// Passing a bare opacity to either push method uses source-over blending.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Layer {
    alpha: f32,
    blend: BlendMode,
    transform: Affine,
    filter: Option<crate::filter::GaussianBlur>,
}

impl Layer {
    /// Composite at the given opacity in scene coordinates.
    pub fn new(alpha: f32) -> Self {
        Self {
            alpha,
            blend: BlendMode::default(),
            transform: Affine::IDENTITY,
            filter: None,
        }
    }

    plico::builder_setters! {
        /// How the isolated result is combined with the background.
        blend(mode: impl Into<BlendMode>) => blend = mode.into();
        /// The coordinate space of the clip and filter. Children keep their own transforms.
        transform(transform: Affine);
        /// Blur the isolated result before compositing it.
        blur(filter: impl Into<Option<crate::filter::GaussianBlur>>) => filter = filter.into();
    }
}

impl From<f32> for Layer {
    fn from(alpha: f32) -> Self {
        Self::new(alpha)
    }
}

/// Cloneable retained scene fragment.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    tolerance: f64,
    text_motion: Vec2,
    /// Recorded paint commands.
    pub commands: CommandBuffer,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            tolerance: 0.1,
            text_motion: Vec2::ZERO,
            commands: CommandBuffer::default(),
        }
    }
}

impl Scene {
    /// Translate a retained fragment's native text while sampling glyph coverage
    /// at the original position. The displacement is in fragment-local pixels.
    #[doc(hidden)]
    pub fn with_text_motion(mut self, offset: Vec2) -> Self {
        self.text_motion = offset;
        self
    }

    fn accumulated_text_motion(&self, output: Affine, inherited: Vec2) -> Vec2 {
        if self.text_motion == Vec2::ZERO {
            return inherited;
        }
        let [a, b, c, d, _, _] = output.as_coeffs();
        inherited
            + Vec2::new(
                a * self.text_motion.x + c * self.text_motion.y,
                b * self.text_motion.x + d * self.text_motion.y,
            )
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
        self.expand_commands(&mut commands, Affine::IDENTITY, &mut 0);
        Self {
            tolerance: self.tolerance,
            commands: commands.into(),
            text_motion: Vec2::ZERO,
        }
    }

    /// Direct retained children in paint order, in their own coordinate systems.
    /// Use [`Self::find_command_map`] to inspect transformed commands recursively.
    pub fn fragments(&self) -> impl DoubleEndedIterator<Item = &Scene> {
        self.commands.iter().filter_map(|command| match command {
            PaintCommand::Fragment { scene, .. } => Some(scene),
            _ => None,
        })
    }

    /// Inspect commands in paint order with fragment transforms and text motion
    /// applied. Stops on the first match without allocating a flattened scene.
    pub fn find_command_map<T>(
        &self,
        mut select: impl FnMut(&PaintCommand) -> Option<T>,
    ) -> Option<T> {
        let mut result = None;
        self.any_command(|command| {
            result = select(command);
            result.is_some()
        });
        result
    }

    /// Whether a command in the expanded scene matches the predicate.
    pub fn any_command(&self, mut matches: impl FnMut(&PaintCommand) -> bool) -> bool {
        self.query_commands(&mut |command| {
            if matches(command) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .is_break()
    }

    /// Project the matching commands in paint order without copying unrelated
    /// geometry, image resources or text runs into a temporary flat scene.
    pub fn collect_commands<T>(
        &self,
        mut select: impl FnMut(&PaintCommand) -> Option<T>,
    ) -> Vec<T> {
        let mut selected = Vec::new();
        self.for_each_command(|c| selected.extend(select(c)));
        selected
    }

    /// Count matching commands across all retained fragments without collecting them.
    pub fn count_commands(&self, mut matches: impl FnMut(&PaintCommand) -> bool) -> usize {
        let mut count = 0;
        self.for_each_command(|c| count += usize::from(matches(c)));
        count
    }

    /// Visit the flat paint stream in order, including fragment transforms and text
    /// motion. The visitor borrows each command only for the duration of the call.
    pub fn for_each_command(&self, mut visit: impl FnMut(&PaintCommand)) {
        let _ = self.query_commands(&mut |command| {
            visit(command);
            ControlFlow::Continue(())
        });
    }

    fn query_commands(
        &self,
        visit: &mut dyn FnMut(&PaintCommand) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.visit_expanded(Affine::IDENTITY, Vec2::ZERO, &mut 0, &mut |command| {
            visit(&command)
        })
    }

    fn expand_commands(&self, output: &mut Vec<PaintCommand>, transform: Affine, skip: &mut usize) {
        let _ = self.visit_expanded(transform, Vec2::ZERO, skip, &mut |command| {
            output.push(command.into_owned());
            ControlFlow::Continue(())
        });
    }

    // A retained prefix counts expanded commands. Skip entire fragments without
    // projecting their children, then resume at the same position as full replay.
    fn visit_expanded(
        &self,
        transform: Affine,
        inherited_motion: Vec2,
        skip: &mut usize,
        visit: &mut impl FnMut(Cow<'_, PaintCommand>) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let motion = self.accumulated_text_motion(transform, inherited_motion);
        for command in &self.commands {
            match command {
                PaintCommand::Fragment {
                    scene,
                    transform: local,
                } => {
                    if *skip > 0 {
                        let count = scene.commands.expanded_size().commands;
                        if count <= *skip {
                            *skip -= count;
                            continue;
                        }
                    }
                    scene.visit_expanded(transform * *local, motion, skip, visit)?;
                }
                _ if *skip > 0 => *skip -= 1,
                command => visit(command.projected(transform, motion))?,
            }
        }
        ControlFlow::Continue(())
    }

    /// Create an empty scene with a path flattening tolerance.
    pub fn with_tolerance(tolerance: f64) -> Self {
        Self {
            tolerance,
            text_motion: Vec2::ZERO,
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
        kind: ShadowKind,
    ) {
        self.commands.push(PaintCommand::BoxShadow {
            transform,
            rect,
            brush,
            profile,
            kind,
        });
    }
}

/// Which side of a shadow to draw and how to align its caster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShadowKind {
    /// Snap the caster in device space before blurring it.
    Drop,
    /// Already aligned caster. Exclude the local rounded face unless clipped separately.
    Outer {
        /// Local face and radius to exclude, if the clip does not already exclude it.
        cutout: Option<(Rect, f64)>,
    },
    /// Paint the complement of a blurred rounded hole within the command bounds.
    Inset {
        /// Caster bounds before blurring and inverting coverage.
        hole: Rect,
    },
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

impl ShadowProfile {
    /// Continuous corners by default, like box fills and clips.
    pub const fn new(radius: f64, std_dev: f64) -> Self {
        Self {
            radius,
            std_dev,
            corner_smoothing: 1.,
        }
    }
    plico::builder_setters! {
        /// Blend circular and continuous corners.
        smoothing(value:f32) => corner_smoothing=value;
    }
}

fn own_brush(brush: BrushRef<'_>) -> Brush {
    match brush {
        BrushRef::Solid(color) => Brush::Solid(color),
        BrushRef::Gradient(gradient) => Brush::Gradient(gradient.clone()),
        BrushRef::Image(image) => Brush::Image(image.to_owned()),
    }
}

impl Scene {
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
        self.fill_transformed(transform, image, &bounds);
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
            self.fill_transformed(transform, Color::from_rgba8(r, g, b, a), &rect);
        });
    }

    /// Remove every recorded operation.
    pub fn reset(&mut self) {
        self.commands.clear();
        self.text_motion = Vec2::ZERO;
    }

    /// Isolate a group within the current output clip. End with [`Self::pop_layer`].
    pub fn push_layer(&mut self, layer: impl Into<Layer>) {
        self.record_layer(layer.into(), None);
    }

    /// Isolate a group and intersect its output with a shape in layer coordinates.
    pub fn push_clipped_layer(&mut self, layer: impl Into<Layer>, clip: &impl Shape) {
        self.record_layer(layer.into(), Some(PaintShape::record(clip, self.tolerance)));
    }

    fn record_layer(&mut self, layer: Layer, clip: Option<PaintShape>) {
        self.commands.push(PaintCommand::PushLayer {
            blend: layer.blend,
            alpha: layer.alpha,
            transform: layer.transform,
            clip,
            filter: layer.filter,
        });
    }

    /// Fade a group as one unit. Opaque content draws directly, without isolation.
    /// `bounds` limits the intermediate layer only while fading. Use an explicit
    /// clip for content that must stay clipped even at full opacity.
    #[inline]
    pub fn fade(&mut self, opacity: f32, bounds: Option<Rect>, paint: impl FnOnce(&mut Scene)) {
        if opacity < 1. {
            match bounds {
                Some(rect) => self.push_clipped_layer(opacity, &rect),
                None => self.push_layer(opacity),
            }
            paint(self);
            self.pop_layer();
        } else {
            paint(self);
        }
    }

    /// Intersect the current clip with a shape in scene coordinates.
    #[inline]
    pub fn push_clip(&mut self, clip: &impl Shape) {
        self.push_clip_layer(Affine::IDENTITY, clip);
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

    /// Stroke in scene coordinates, with the brush aligned to the shape.
    #[inline]
    pub fn stroke_shape<'a>(
        &mut self,
        style: &Stroke,
        brush: impl Into<BrushRef<'a>>,
        shape: &impl Shape,
    ) {
        self.stroke_transformed(style, Affine::IDENTITY, brush, shape);
    }

    /// Stroke with the brush aligned to the transformed shape.
    #[inline]
    pub fn stroke_transformed<'a>(
        &mut self,
        style: &Stroke,
        transform: Affine,
        brush: impl Into<BrushRef<'a>>,
        shape: &impl Shape,
    ) {
        self.stroke(style, transform, brush, None, shape);
    }

    /// Transform the shape and brush together, using the nonzero winding rule.
    #[inline]
    pub fn fill_transformed<'a>(
        &mut self,
        transform: Affine,
        brush: impl Into<BrushRef<'a>>,
        shape: &impl Shape,
    ) {
        self.fill(Fill::NonZero, transform, brush, None, shape);
    }

    /// Fill in scene coordinates using the nonzero winding rule.
    #[inline]
    pub fn fill_shape<'a>(&mut self, brush: impl Into<BrushRef<'a>>, shape: &impl Shape) {
        self.fill_transformed(Affine::IDENTITY, brush, shape);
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

    /// Record positioned glyphs from a vector or iterator directly into the retained run.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_glyphs<'a>(
        &mut self,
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
        glyphs: impl IntoIterator<Item = Glyph>,
    ) {
        self.commands.push(PaintCommand::GlyphRun {
            offset: [0.; 2],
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
            glyphs: glyphs.into_iter().collect(),
        });
    }

    /// Draw a shadow using the authored continuous-corner profile.
    pub fn draw_box_shadow(
        &mut self,
        transform: Affine,
        rect: Rect,
        brush: Color,
        profile: ShadowProfile,
    ) {
        self.box_shadow(transform, rect, brush, profile, ShadowKind::Drop);
    }
    /// Draw a clipped hole complement using the authored corner profile.
    pub fn draw_inset_box_shadow(
        &mut self,
        transform: Affine,
        bounds: Rect,
        hole: Rect,
        brush: Color,
        profile: ShadowProfile,
    ) {
        self.box_shadow(
            transform,
            bounds,
            brush,
            profile,
            ShadowKind::Inset { hole },
        );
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

    /// Append the commands of a scene in the current coordinate system.
    pub fn append(&mut self, scene: Scene) {
        self.append_scene(scene, Affine::IDENTITY);
    }

    /// Append a retained fragment under `transform`.
    pub fn append_scene(&mut self, scene: Scene, transform: Affine) {
        if scene.text_motion != Vec2::ZERO || Arc::strong_count(&scene.commands.0) != 1 {
            scene.expand_commands(&mut self.commands, transform, &mut 0);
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

    /// Append a transient scale animation while keeping native text shaped at
    /// its resting density. Use ordinary append_scene for persistent zoom.
    pub fn append_scale_animation(&mut self, scene: Scene, transform: Affine, device_scale: f64) {
        let start = self.commands.len();
        // Resolve child transforms before applying the animation. Dividing
        // the composed scale back out would introduce noisy cache keys.
        self.append(scene);
        for command in &mut self.commands[start..] {
            match command {
                PaintCommand::Paragraph { request, transform }
                | PaintCommand::MovingParagraph {
                    request, transform, ..
                } => {
                    let density = transform.as_coeffs()[0] * device_scale;
                    if density.is_finite() && density > 0. {
                        let request = Arc::make_mut(request);
                        request.raster_scale_hint.get_or_insert(density);
                        request.raster_unhinted = true;
                    }
                }
                PaintCommand::GlyphRun { hint, .. } => *hint = false,
                _ => {}
            }
            command.apply_transform(transform);
        }
    }

    /// Retain a reusable subtree as one command.
    pub fn append_cached_scene(&mut self, scene: Scene, transform: Affine) {
        if !scene.commands.is_empty() {
            self.commands
                .push(PaintCommand::Fragment { scene, transform });
        }
    }

    /// Draw a retained custom WGSL effect. Empty surfaces emit no commands.
    pub fn draw_shader_effect(&mut self, effect: ShaderEffect, transform: Affine) {
        if effect.logical_size.iter().any(|side| *side <= 0.) {
            return;
        }
        self.commands
            .push(PaintCommand::Shader { effect, transform });
    }
}

impl From<ShaderEffect> for Scene {
    fn from(effect: ShaderEffect) -> Self {
        let mut scene = Self::new();
        scene.draw_shader_effect(effect, Affine::IDENTITY);
        scene
    }
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;
    #[test]
    fn scale_animation_preserves_nested_text_density_and_resting_scene() {
        let request = Arc::new(crate::testing::plain_paragraph(
            "Remind me",
            16.,
            Some(264.),
        ));
        let mut label = Scene::new();
        label.draw_paragraph(request.clone(), Affine::IDENTITY);
        let mut panel = Scene::new();
        panel.append_cached_scene(label, Affine::scale(1.25));
        for scale in [0.33, 0.789, 1.04] {
            let mut frame = Scene::new();
            let animation = Affine::translate((18., 27.)) * Affine::scale(scale);
            frame.append_scale_animation(panel.clone(), animation, 1.75);
            let PaintCommand::Paragraph {
                request: moving,
                transform,
            } = &frame.commands[0]
            else {
                panic!("missing animated paragraph");
            };
            assert_eq!(*transform, animation * Affine::scale(1.25));
            assert_eq!(moving.raster_scale_hint, Some(1.75 * 1.25));
            assert!(moving.raster_unhinted);
            assert_eq!(moving.width, request.width);
        }
        assert_eq!(request.raster_scale_hint, None);
        assert!(!request.raster_unhinted);
    }

    #[test]
    fn shadow_convenience_methods_follow_the_continuous_default() {
        let mut scene = Scene::new();
        scene.draw_box_shadow(
            Affine::IDENTITY,
            Rect::new(0., 0., 40., 24.),
            Color::BLACK,
            crate::ShadowProfile::new(6., 2.),
        );
        scene.draw_inset_box_shadow(
            Affine::IDENTITY,
            Rect::new(0., 0., 40., 24.),
            Rect::new(2., 2., 38., 22.),
            Color::BLACK,
            crate::ShadowProfile::new(4., 2.),
        );
        std::assert_matches!(
            scene.commands[0],
            PaintCommand::BoxShadow {
                kind: crate::ShadowKind::Drop,
                profile: crate::ShadowProfile {
                    corner_smoothing: 1.,
                    ..
                },
                ..
            }
        );
        std::assert_matches!(
            scene.commands[1],
            PaintCommand::BoxShadow {
                kind: crate::ShadowKind::Inset { .. },
                profile: crate::ShadowProfile {
                    corner_smoothing: 1.,
                    ..
                },
                ..
            }
        );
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
        leaf.fill_shape(Color::WHITE, &rect);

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
            expected.fill_transformed(transform, Color::WHITE, &rect);
        }
        assert_eq!(scene.flattened(), expected);
        let mut visited = 0;
        let transformed = scene.find_command_map(|command| {
            visited += 1;
            (command == &expected.commands[1]).then_some(visited)
        });
        assert_eq!(transformed, Some(2));
        assert_eq!(visited, 2, "queries stop at the first matching command");
        let mut appended = Scene::new();
        appended.append(scene.clone());
        assert_eq!(appended, expected);
        assert!(
            scene
                .commands
                .iter()
                .all(|op| matches!(op, PaintCommand::Fragment { .. }))
        );
        let mut owned = Scene::new();
        owned.append(scene);
        assert_eq!(owned, expected);
    }
}
