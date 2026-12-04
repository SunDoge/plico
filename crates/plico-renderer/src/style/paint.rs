use super::*;

/// Logical corner radii in clockwise order, starting at the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerRadii {
    /// Top-left radius.
    pub top_left: f32,
    /// Top-right radius.
    pub top_right: f32,
    /// Bottom-right radius.
    pub bottom_right: f32,
    /// Bottom-left radius.
    pub bottom_left: f32,
}

impl CornerRadii {
    /// Create four equal corner radii.
    #[must_use]
    pub const fn uniform(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    /// Round only the two corners on the outside of a joined segment.
    pub const fn outside(radius: f32, right: bool) -> Self {
        let (left, right) = if right { (0., radius) } else { (radius, 0.) };
        Self {
            top_left: left,
            top_right: right,
            bottom_right: right,
            bottom_left: left,
        }
    }

    /// Return the largest corner radius.
    #[must_use]
    pub fn max(self) -> f32 {
        self.top_left
            .max(self.top_right)
            .max(self.bottom_right)
            .max(self.bottom_left)
    }

    /// Inset every corner, clamping at zero.
    #[must_use]
    pub fn inset(self, amount: f32) -> Self {
        Self {
            top_left: (self.top_left - amount).max(0.0),
            top_right: (self.top_right - amount).max(0.0),
            bottom_right: (self.bottom_right - amount).max(0.0),
            bottom_left: (self.bottom_left - amount).max(0.0),
        }
    }

    /// Inset each corner by the larger of its adjacent box-edge insets.
    ///
    /// This maps a rounded border box onto an inner content box. A content
    /// corner that is already past either curved edge becomes square instead
    /// of incorrectly clipping native widget paint a second time.
    #[must_use]
    pub fn inset_sides(self, [top, right, bottom, left]: [f32; 4]) -> Self {
        Self {
            top_left: (self.top_left - left.max(top)).max(0.0),
            top_right: (self.top_right - right.max(top)).max(0.0),
            bottom_right: (self.bottom_right - right.max(bottom)).max(0.0),
            bottom_left: (self.bottom_left - left.max(bottom)).max(0.0),
        }
    }

    /// Expand every corner, clamping at zero.
    #[must_use]
    pub fn expand(self, amount: f32) -> Self {
        Self {
            top_left: (self.top_left + amount).max(0.0),
            top_right: (self.top_right + amount).max(0.0),
            bottom_right: (self.bottom_right + amount).max(0.0),
            bottom_left: (self.bottom_left + amount).max(0.0),
        }
    }

    /// Convert to the tuple order expected by Kurbo.
    #[must_use]
    pub fn as_f64_tuple(self) -> (f64, f64, f64, f64) {
        (
            f64::from(self.top_left),
            f64::from(self.top_right),
            f64::from(self.bottom_right),
            f64::from(self.bottom_left),
        )
    }
}

#[derive(Clone)]
/// Host-owned vector geometry and its renderer-independent paint contract.
pub struct VectorPath {
    /// Decoded local-coordinate geometry.
    pub path: Arc<kurbo::BezPath>,
    /// Optional fill color.
    pub fill: Option<Color>,
    /// Optional stroke color.
    pub stroke: Option<Color>,
    /// Even-odd rather than non-zero filling.
    pub even_odd: bool,
    /// Vello stroke configuration, including width, caps and joins.
    pub stroke_style: kurbo::Stroke,
}

pub use plico::CursorStyle;

#[derive(Clone, Debug, PartialEq)]
/// One affine transform operation in authored order.
pub enum PaintTransform {
    /// Translate by horizontal and vertical lengths.
    Translate(IrLength, IrLength),
    /// Scale horizontally and vertically around the transform origin.
    Scale(f32, f32),
    /// Rotate by radians.
    Rotate(f32),
    /// Skew horizontally and vertically by radians.
    Skew(f32, f32),
    /// Explicit `[a, b, c, d, e, f]` affine coefficients.
    Matrix([f32; 6]),
}

impl PaintTransform {
    pub(super) fn from_ir(value: &IrValue) -> Option<Self> {
        let kind = field(value, "kind")?.keyword()?;
        let value = field(value, "value")?;
        let list = match value {
            IrValue::List { values } => Some(values.as_slice()),
            _ => None,
        };
        let length = |v: &IrValue| match v {
            IrValue::Length { value } => Some(value.clone()),
            IrValue::Number { value } if *value == 0.0 => Some(IrLength::Px { value: 0.0 }),
            _ => None,
        };
        match kind {
            "translate" => Some(Self::Translate(length(&list?[0])?, length(&list?[1])?)),
            "translateX" => Some(Self::Translate(length(value)?, IrLength::Px { value: 0.0 })),
            "translateY" => Some(Self::Translate(IrLength::Px { value: 0.0 }, length(value)?)),
            "scale" => Some(Self::Scale(list?[0].number()?, list?[1].number()?)),
            "scaleX" => Some(Self::Scale(value.number()?, 1.0)),
            "scaleY" => Some(Self::Scale(1.0, value.number()?)),
            "rotate" | "rotateZ" => Some(Self::Rotate(value.number()?)),
            "skew" => Some(Self::Skew(list?[0].number()?, list?[1].number()?)),
            "skewX" => Some(Self::Skew(value.number()?, 0.0)),
            "skewY" => Some(Self::Skew(0.0, value.number()?)),
            "matrix" => {
                let v = list?;
                Some(Self::Matrix([
                    v[0].number()?,
                    v[1].number()?,
                    v[2].number()?,
                    v[3].number()?,
                    v[4].number()?,
                    v[5].number()?,
                ]))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
/// Resolved box shadow: outer behind the node, inset above its background.
pub struct Shadow {
    /// Paint the complement of the blurred hole inside the node.
    pub inset: bool,
    /// Horizontal offset in logical pixels.
    pub offset_x: f32,
    /// Vertical offset in logical pixels.
    pub offset_y: f32,
    /// Expansion before blur in logical pixels.
    pub spread: f32,
    /// Gaussian blur standard deviation.
    pub std_dev: f32,
    /// Shadow color including opacity.
    pub color: Color,
    /// Optional corner radius override.
    pub radius: Option<f32>,
}

impl Shadow {
    pub(super) fn from_ir(value: &IrValue) -> Option<Self> {
        let px = |name| match field(value, name)? {
            IrValue::Length {
                value: IrLength::Px { value },
            } => Some(*value),
            IrValue::Number { value } => Some(*value),
            _ => None,
        };
        Some(Self {
            inset: false,
            offset_x: px("x")?,
            offset_y: px("y")?,
            spread: px("spread")?,
            std_dev: px("stdDev")?,
            color: ir_color(field(value, "color")?)?,
            radius: field(value, "radius").and_then(|_| px("radius")),
        })
    }
}

/// Parent-propagated values for CSS-inherited paint properties.
///
/// Used when resolving [`DeclaredPaint`] → [`Paint`]. Seeded at the document
/// root with CSS initial values.
#[derive(Clone, Debug, PartialEq)]
pub struct InheritedPaint {
    /// Resolved platform cursor.
    pub cursor: CursorStyle,
    /// Resolved foreground/text color.
    pub text_color: Color,
    /// Resolved font size in logical pixels.
    pub font_size: f32,
    /// Resolved numeric CSS font weight.
    pub font_weight: f32,
    /// Whether text uses an italic face or synthetic skew.
    pub font_italic: bool,
    /// Resolved additional spacing between glyphs in logical pixels.
    pub letter_spacing: f32,
    /// Resolved line height and whether it is font-relative.
    pub line_height: Option<(f32, bool)>,
    /// Whether normal inline wrapping is allowed.
    pub wrap_text: bool,
    /// Whether pointer text selection is allowed.
    pub text_selectable: bool,
    /// Whether one selection gesture selects the complete text node.
    pub text_select_all: bool,
    /// Resolved horizontal alignment.
    pub text_align: TextAlign,
    /// Resolved preferred font family.
    pub font_family: Option<Arc<str>>,
}

impl Default for InheritedPaint {
    fn default() -> Self {
        Self {
            cursor: CursorStyle::Default,
            text_color: Color::BLACK,
            font_size: 16.0,
            font_weight: 400.0,
            font_italic: false,
            letter_spacing: 0.0,
            line_height: None,
            wrap_text: true, // CSS `white-space: normal`
            text_selectable: true,
            text_select_all: false,
            text_align: TextAlign::Start,
            font_family: None,
        }
    }
}

/// Paint properties as authored after cascade (class rules + inline).
///
/// Inherited fields are `Option`: `None` means the node did **not** declare
/// the property and must inherit from the parent. This is deliberately
/// separate from [`Paint`], which holds only fully resolved values used by
/// layout/render. Do not encode "declared vs default" as dual fields on
/// `Paint` (e.g. `wrap_text` + `wrap_text_declared`).
#[derive(Clone, Debug)]
pub struct DeclaredPaint {
    /// Authored background fill.
    pub background: Option<Color>,
    /// Node opacity before ancestor composition.
    pub opacity: f32,
    /// Static transform list in authored order.
    pub transform: Vec<PaintTransform>,
    /// Transform pivot relative to the border box.
    pub transform_origin: [IrLength; 2],
    /// Outer shadows rendered behind the border box.
    pub shadows: Vec<Shadow>,
    /// Per-corner radii in logical pixels.
    pub border_radii: CornerRadii,
    /// Uniform border (width px, color).
    pub border: Option<(f32, Color)>,
    /// Outline width in logical pixels. Unlike borders, this does not affect layout.
    pub outline_width: f32,
    /// Gap between the border box and outline.
    pub outline_offset: f32,
    /// Outline color; `None` disables outline painting.
    pub outline_color: Option<Color>,
    /// Authored platform cursor, or inheritance when absent.
    pub cursor: Option<CursorStyle>,
    /// Authored foreground color, or inheritance when absent.
    pub text_color: Option<Color>,
    /// Authored font size, or inheritance when absent.
    pub font_size: Option<f32>,
    /// Authored numeric font weight, or inheritance when absent.
    pub font_weight: Option<f32>,
    /// Authored font style, or inheritance when absent.
    pub font_italic: Option<bool>,
    /// Authored additional spacing between glyphs, or inheritance when absent.
    pub letter_spacing: Option<f32>,
    /// `(value, relative)` where relative means a font-size multiplier.
    pub line_height: Option<(f32, bool)>,
    /// Own `white-space` → wrap mapping. `None` = inherit.
    pub wrap_text: Option<bool>,
    /// Whether overflowing inline text is shortened with an ellipsis.
    pub text_ellipsis: bool,
    /// Own `user-select` mapping. `None` = inherit.
    pub text_selectable: Option<bool>,
    /// Own `user-select: all` mapping, or inheritance when absent.
    pub text_select_all: Option<bool>,
    /// Own text alignment, or inheritance when absent.
    pub text_align: Option<TextAlign>,
    /// Whether the node itself participates in pointer hit testing.
    pub pointer_events: bool,
    /// Sibling-relative paint/hit order inside its overlay plane.
    pub z_index: i32,
    /// Own preferred font family, or inheritance when absent.
    pub font_family: Option<Arc<str>>,
}

impl Default for DeclaredPaint {
    fn default() -> Self {
        Self {
            background: None,
            opacity: 1.0,
            transform: Vec::new(),
            transform_origin: [
                IrLength::Percent { value: 0.5 },
                IrLength::Percent { value: 0.5 },
            ],
            shadows: Vec::new(),
            border_radii: CornerRadii::default(),
            border: None,
            outline_width: 0.0,
            outline_offset: 0.0,
            outline_color: None,
            cursor: None,
            text_color: None,
            font_size: None,
            font_weight: None,
            font_italic: None,
            letter_spacing: None,
            line_height: None,
            wrap_text: None,
            text_ellipsis: false,
            text_selectable: None,
            text_select_all: None,
            text_align: None,
            pointer_events: true,
            z_index: 0,
            font_family: None,
        }
    }
}

impl DeclaredPaint {
    /// Resolve declared + parent-inherited values into the node's own
    /// contribution to the inheritance chain (still no host content fields).
    pub fn resolve_inherited(&self, parent: &InheritedPaint) -> InheritedPaint {
        InheritedPaint {
            cursor: self.cursor.unwrap_or(parent.cursor),
            text_color: self.text_color.unwrap_or(parent.text_color),
            font_size: self.font_size.unwrap_or(parent.font_size),
            font_weight: self.font_weight.unwrap_or(parent.font_weight),
            font_italic: self.font_italic.unwrap_or(parent.font_italic),
            letter_spacing: self.letter_spacing.unwrap_or(parent.letter_spacing),
            line_height: self.line_height.or(parent.line_height),
            wrap_text: self.wrap_text.unwrap_or(parent.wrap_text),
            text_selectable: self.text_selectable.unwrap_or(parent.text_selectable),
            text_select_all: self.text_select_all.unwrap_or(parent.text_select_all),
            text_align: self.text_align.unwrap_or(parent.text_align),
            font_family: self
                .font_family
                .clone()
                .or_else(|| parent.font_family.clone()),
        }
    }

    /// Build a fully resolved [`Paint`] for layout/render.
    ///
    /// `host` carries non-CSS content (text runs, svg, widget scenes, …) that
    /// the cascade does not own and must survive re-resolution.
    pub fn resolve(&self, parent: &InheritedPaint, host: HostPaint) -> Paint {
        let inherited = self.resolve_inherited(parent);
        Paint {
            background: self.background,
            box_decoration: None,
            opacity: self.opacity,
            transform: self.transform.clone(),
            transform_origin: self.transform_origin.clone(),
            runtime_transform: host.runtime_transform,
            motion_transform: host.motion_transform,
            raster_scale_correction: host.raster_scale_correction,
            motion_opacity: host.motion_opacity,
            overlay_plane: host.overlay_plane,
            scrollbar: host.scrollbar,
            shadows: self.shadows.clone(),
            border_radii: self.border_radii,
            border: self.border,
            outline_width: self.outline_width,
            outline_offset: self.outline_offset,
            outline_color: self.outline_color,
            cursor: inherited.cursor,
            backdrop_blur: 0.,
            foreground_blur: 0.,
            // Plico uses MyGO's continuous contour by default on every
            // platform. Fully rounded circles and capsules clamp back to
            // exact circular arcs in `corner_shape`.
            corner_smoothing: 1.,
            sticky_insets: StickyInsets::default(),
            sticky_push: false,
            text: host.text,
            flags: PaintFlags::empty(),
            text_runs: host.text_runs,
            selection_rects: host.selection_rects,
            text_color: inherited.text_color,
            font_size: inherited.font_size,
            font_weight: inherited.font_weight,
            font_italic: inherited.font_italic,
            letter_spacing: inherited.letter_spacing,
            line_height: inherited.line_height,
            wrap_text: inherited.wrap_text,
            text_ellipsis: self.text_ellipsis,
            text_max_lines: host.text_max_lines,
            text_clip_lines: host.text_clip_lines,
            text_selectable: inherited.text_selectable,
            text_select_all: inherited.text_select_all,
            text_align: inherited.text_align,
            pointer_events: self.pointer_events,
            z_index: self.z_index,
            font_family: inherited.font_family,
            svg: host.svg,
            vector_path: host.vector_path,
            image: host.image,
            widget: host.widget,
            intrinsic_size: host.intrinsic_size,
        }
    }
}

/// Host-owned stacking plane. CSS `z-index` only orders siblings inside one
/// plane; it cannot move content above modal or system UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlayPlane {
    #[default]
    /// Ordinary application content.
    Content,
    /// Popovers, menus, and other non-modal floating content.
    Floating,
    /// Active modal surfaces and their backdrops.
    Modal,
    /// Host/system UI that must remain above application modals.
    System,
    /// Development overlays rendered above every product surface.
    Debug,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Visibility policy for host-owned overlay scrollbars.
pub enum ScrollbarVisibility {
    #[default]
    /// Show during scrolling/interaction, then fade out.
    Auto,
    /// Keep visible whenever the corresponding axis is scrollable.
    Always,
    /// Never paint or hit-test a native scrollbar.
    Hidden,
}

/// Host-owned appearance for native overlay scrollbars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarStyle {
    /// Visibility and auto-hide policy.
    pub visibility: ScrollbarVisibility,
    /// Idle delay before an automatic scrollbar begins fading.
    pub hide_delay: std::time::Duration,
    /// Fade duration after [`Self::hide_delay`].
    pub fade_duration: std::time::Duration,
    /// Track and pointer-hit lane thickness in logical pixels.
    pub track_thickness: f32,
    /// Visible thumb thickness, centered inside [`Self::track_thickness`].
    pub thumb_thickness: f32,
    /// Gap between the thumb and each end of its track.
    pub end_margin: f32,
    /// Minimum draggable thumb length.
    pub min_thumb_length: f32,
    /// Negative means half the thumb thickness.
    pub radius: f32,
    /// Track fill.
    pub track_color: Color,
    /// Resting thumb fill.
    pub thumb_color: Color,
    /// Hovered thumb fill.
    pub hover_color: Color,
    /// Actively dragged thumb fill.
    pub active_color: Color,
}

impl Default for ScrollbarStyle {
    fn default() -> Self {
        Self {
            visibility: ScrollbarVisibility::Auto,
            hide_delay: std::time::Duration::from_millis(500),
            fade_duration: std::time::Duration::from_millis(200),
            track_thickness: 12.0,
            thumb_thickness: 6.0,
            end_margin: 2.0,
            min_thumb_length: 24.0,
            radius: -1.0,
            track_color: Color::TRANSPARENT,
            thumb_color: Color::from_rgba8(100, 116, 139, 190),
            hover_color: Color::from_rgba8(100, 116, 139, 225),
            active_color: Color::from_rgba8(71, 85, 105, 255),
        }
    }
}

/// Retained transform information only needed while a node moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MotionTransform {
    /// Use the authored runtime transform as-is.
    #[default]
    None,
    /// An animation-owned affine replaces the authored runtime transform.
    Affine([f32; 6]),
    /// The runtime transform is the sampled translation. This is its resting origin.
    RestingTranslation([f32; 2]),
}

/// Per-picture presentation sampled without rebuilding the view.
#[derive(Clone, Debug)]
pub struct PictureBlend {
    /// Outgoing parsed vector artwork.
    pub previous_svg: Option<Arc<crate::svg::SvgImage>>,
    /// Outgoing decoded bitmap.
    pub previous_image: Option<Arc<crate::image::RasterImage>>,
    /// Tint used by the outgoing symbol.
    pub previous_color: Color,
    /// Normalized opacity of the incoming picture.
    pub progress: f32,
    /// Permit symbol scaling when spatial motion is enabled.
    pub scale_icons: bool,
}

/// Host-owned paint content that is not part of the CSS cascade.
#[derive(Clone, Default)]
pub struct HostPaint {
    /// Plain text content owned by the host node.
    pub text: Option<Arc<str>>,
    /// Styled byte ranges within [`Self::text`].
    pub text_runs: Arc<[crate::text::TextRun]>,
    /// Selection highlights in text-layout-local coordinates.
    pub selection_rects: Arc<[[f32; 4]]>,
    /// Maximum rendered text lines; zero means unlimited.
    pub text_max_lines: u32,
    /// Whether a multiline clamp clips instead of appending an ellipsis.
    pub text_clip_lines: bool,
    /// Parsed SVG retained by an SVG root node.
    pub svg: Option<Arc<crate::svg::SvgImage>>,
    /// Typed vector path retained by a `<vector-path>` node.
    pub vector_path: Option<Arc<VectorPath>>,
    /// Decoded raster image retained by a replaced image node.
    pub image: Option<Arc<crate::image::RasterImage>>,
    /// Scene fragment painted by a Rust widget.
    pub widget: Option<Arc<crate::Scene>>,
    /// Intrinsic content size used for automatic layout axes.
    pub intrinsic_size: Option<[f32; 2]>,
    /// Host-driven affine coefficients composed after static transforms.
    pub runtime_transform: Option<[f32; 6]>,
    /// Renderer-owned motion transform state.
    pub motion_transform: MotionTransform,
    /// Stable raster scale divided by sampled scale during motion; zero means identity.
    pub raster_scale_correction: f32,
    /// Renderer-owned opacity multiplier.
    pub motion_opacity: Option<f32>,
    /// Host-owned stacking plane.
    pub overlay_plane: OverlayPlane,
    /// Host-owned overlay-scrollbar appearance.
    pub scrollbar: Option<Arc<ScrollbarStyle>>,
}

bitflags::bitflags! {
    /// Compact presentation flags shared by text and control chrome.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct PaintFlags: u8 {
        /// Report a single-line baseline centered in the control's content box.
        const CENTERED_BASELINE = 1 << 0;
        /// Draw a continuous underline from the shaped text geometry.
        const UNDERLINE = 1 << 1;
        /// The outline projects above the other children of the same group.
        const JOINED = 1 << 2;
        /// The joined control has its outside corners on the right.
        const JOINED_RIGHT = 1 << 3;
        /// The joined control shares a one-point border with its group.
        const JOINED_BORDERED = 1 << 4;
        /// Fill the image box at the source aspect ratio and clip overflow.
        const IMAGE_COVER = 1 << 5;
        /// Built-in widget chrome may extend past the node's rounded border.
        const WIDGET_OVERFLOW = 1 << 6;
        /// Shape digits with OpenType tabular figures (`tnum`).
        const TABULAR_NUMS = 1 << 7;
    }
}

impl PaintFlags {
    /// Set the three flags describing a joined control, independently of text.
    pub fn with_joined_edge(mut self, edge: Option<plico::JoinedEdge>) -> Self {
        self.set(Self::JOINED, edge.is_some());
        self.set(
            Self::JOINED_RIGHT,
            edge.is_some_and(plico::JoinedEdge::outer_right),
        );
        self.set(
            Self::JOINED_BORDERED,
            edge.is_some_and(|edge| edge.border_width() > 0.),
        );
        self
    }

    /// The outline's outer edge and whether it includes the group's border.
    pub fn joined_edge(self) -> Option<plico::JoinedEdge> {
        self.contains(Self::JOINED).then(|| {
            plico::JoinedEdge::new(
                self.contains(Self::JOINED_RIGHT),
                self.contains(Self::JOINED_BORDERED),
            )
        })
    }
}

/// Box colors stored out of line so ordinary paint keeps the same size.
#[derive(Default)]
pub struct BoxDecoration {
    /// Two-stop linear gradient `(angle_deg, start, end)`.
    pub background_gradient: Option<(f32, Color, Color)>,
    /// Color overrides in `[top, right, bottom, left]` order.
    pub border_edge_colors: Option<[Option<Color>; 4]>,
}

/// Fully resolved paint used by layout and rendering.
///
/// Inherited properties are concrete values — no `Option` meaning "inherit"
/// and no parallel `*_declared` flags. Authored declarations live on
/// [`DeclaredPaint`].
pub struct Paint {
    /// Host-requested backdrop Gaussian sigma in logical pixels.
    pub backdrop_blur: f32,
    /// Gaussian filter over this node and its descendants.
    pub foreground_blur: f32,
    /// Continuous-corner easing, shared by fill/stroke/clip geometry.
    pub corner_smoothing: f32,
    /// Insets relative to the nearest scrollport on each axis.
    pub sticky_insets: StickyInsets,
    /// Whether the next sticky sibling pushes this node away.
    pub sticky_push: bool,
    /// Resolved background fill.
    pub background: Option<Color>,
    /// Additional colors for non-uniform borders and gradient backgrounds.
    pub box_decoration: Option<Arc<BoxDecoration>>,
    /// Node opacity before ancestor composition.
    pub opacity: f32,
    /// Resolved static transform list.
    pub transform: Vec<PaintTransform>,
    /// Resolved transform pivot relative to the border box.
    pub transform_origin: [IrLength; 2],
    /// Host-driven state, composed after the static CSS transform.
    pub runtime_transform: Option<[f32; 6]>,
    /// Renderer-owned motion transform state.
    pub motion_transform: MotionTransform,
    /// Stable raster scale divided by sampled scale during motion; zero means identity.
    pub raster_scale_correction: f32,
    /// Renderer-owned multiplier composed with the authored opacity.
    pub motion_opacity: Option<f32>,
    /// Explicit host stacking plane, ordered before sibling `z-index`.
    pub overlay_plane: OverlayPlane,
    /// Host-owned overlay-scrollbar appearance.
    pub scrollbar: Option<Arc<ScrollbarStyle>>,
    /// Resolved outer shadows.
    pub shadows: Vec<Shadow>,
    /// Per-corner radii in logical pixels.
    pub border_radii: CornerRadii,
    /// Uniform border (width px, color).
    pub border: Option<(f32, Color)>,
    /// Non-layout outline width in logical pixels.
    pub outline_width: f32,
    /// Gap between the border box and outline.
    pub outline_offset: f32,
    /// Outline color.
    pub outline_color: Option<Color>,
    /// Platform cursor inherited by descendants.
    pub cursor: CursorStyle,
    /// Host-owned plain text content.
    pub text: Option<Arc<str>>,
    /// Presentation flags for text and control chrome.
    pub flags: PaintFlags,
    /// Styled byte ranges within [`Self::text`].
    pub text_runs: Arc<[crate::text::TextRun]>,
    /// Selection highlight rectangles in text-layout-local coordinates.
    pub selection_rects: Arc<[[f32; 4]]>,
    /// Resolved foreground/text color.
    pub text_color: Color,
    /// Resolved font size in logical pixels.
    pub font_size: f32,
    /// Resolved numeric CSS font weight.
    pub font_weight: f32,
    /// Whether text uses an italic face or synthetic skew.
    pub font_italic: bool,
    /// Resolved additional spacing between glyphs in logical pixels.
    pub letter_spacing: f32,
    /// `(value, relative)` where relative means a font-size multiplier.
    /// `None` means CSS `normal` (engine default metrics).
    pub line_height: Option<(f32, bool)>,
    /// Whether normal line wrapping is allowed (resolved `white-space`).
    pub wrap_text: bool,
    /// Whether a constrained single line is shortened with an ellipsis.
    pub text_ellipsis: bool,
    /// Maximum rendered text lines; zero means unlimited.
    pub text_max_lines: u32,
    /// Whether a multiline clamp clips instead of appending an ellipsis.
    pub text_clip_lines: bool,
    /// Whether pointer text selection is allowed.
    pub text_selectable: bool,
    /// Whether one selection gesture selects the complete text node.
    pub text_select_all: bool,
    /// Resolved horizontal text alignment.
    pub text_align: TextAlign,
    /// Whether this node is a hit target. `false` (CSS `pointer-events: none`)
    /// makes the node transparent to hit testing — descendants may still hit.
    pub pointer_events: bool,
    /// Sibling-relative paint/hit order (Slint/Qt-Quick z model). Higher z
    /// paints on top and wins hit_test. No DOM stacking context.
    pub z_index: i32,
    /// Resolved font family (`None` = parley default sans-serif).
    pub font_family: Option<Arc<str>>,
    /// Parsed inline SVG attached to an `<svg>` root. Descendant SVG elements
    /// are collapsed into this retained scene fragment by the host runtime.
    pub svg: Option<Arc<crate::svg::SvgImage>>,
    /// Typed vector path attached to a `<vector-path>` node.
    pub vector_path: Option<Arc<VectorPath>>,
    /// A decoded raster image attached to an `<img>` replaced element.
    pub image: Option<Arc<crate::image::RasterImage>>,
    /// A Rust-side `Widget`'s painted scene fragment (e.g. TextInput, Canvas).
    /// Composited by `build_scene` at the node's content-box origin, on top of
    /// the standard bg+border. The host runtime calls `Widget::paint` every
    /// frame and stores the result here.
    pub widget: Option<Arc<crate::Scene>>,
    /// Intrinsic content size supplied by a host widget. CSS known dimensions
    /// override either axis during Taffy measurement.
    pub intrinsic_size: Option<[f32; 2]>,
}

impl Clone for Paint {
    fn clone(&self) -> Self {
        Self {
            backdrop_blur: self.backdrop_blur,
            foreground_blur: self.foreground_blur,
            corner_smoothing: self.corner_smoothing,
            sticky_insets: self.sticky_insets.clone(),
            sticky_push: self.sticky_push,
            background: self.background,
            box_decoration: self.box_decoration.clone(),
            opacity: self.opacity,
            transform: self.transform.clone(),
            transform_origin: self.transform_origin.clone(),
            runtime_transform: self.runtime_transform,
            motion_transform: self.motion_transform,
            raster_scale_correction: self.raster_scale_correction,
            motion_opacity: self.motion_opacity,
            overlay_plane: self.overlay_plane,
            scrollbar: self.scrollbar.clone(),
            shadows: self.shadows.clone(),
            border_radii: self.border_radii,
            border: self.border,
            outline_width: self.outline_width,
            outline_offset: self.outline_offset,
            outline_color: self.outline_color,
            cursor: self.cursor,
            text: self.text.clone(),
            flags: self.flags,
            text_runs: self.text_runs.clone(),
            selection_rects: self.selection_rects.clone(),
            text_color: self.text_color,
            font_size: self.font_size,
            font_weight: self.font_weight,
            font_italic: self.font_italic,
            letter_spacing: self.letter_spacing,
            line_height: self.line_height,
            wrap_text: self.wrap_text,
            text_ellipsis: self.text_ellipsis,
            text_max_lines: self.text_max_lines,
            text_clip_lines: self.text_clip_lines,
            text_selectable: self.text_selectable,
            text_select_all: self.text_select_all,
            text_align: self.text_align,
            pointer_events: self.pointer_events,
            z_index: self.z_index,
            font_family: self.font_family.clone(),
            svg: self.svg.clone(),
            vector_path: self.vector_path.clone(),
            image: self.image.clone(),
            widget: self.widget.clone(),
            intrinsic_size: self.intrinsic_size,
        }
    }
    fn clone_from(&mut self, source: &Self) {
        // Exhaustive destructuring makes new fields a compile error until both
        // clone paths are updated. Shared payloads need no refcount round-trip
        // when rebuilding the same output slot; all values still come from source.
        let Self {
            backdrop_blur,
            foreground_blur,
            corner_smoothing,
            sticky_insets,
            sticky_push,
            background,
            box_decoration,
            opacity,
            transform,
            transform_origin,
            runtime_transform,
            motion_transform,
            raster_scale_correction,
            motion_opacity,
            overlay_plane,
            scrollbar,
            shadows,
            border_radii,
            border,
            outline_width,
            outline_offset,
            outline_color,
            cursor,
            text,
            flags,
            text_runs,
            selection_rects,
            text_color,
            font_size,
            font_weight,
            font_italic,
            letter_spacing,
            line_height,
            wrap_text,
            text_ellipsis,
            text_max_lines,
            text_clip_lines,
            text_selectable,
            text_select_all,
            text_align,
            pointer_events,
            z_index,
            font_family,
            svg,
            vector_path,
            image,
            widget,
            intrinsic_size,
        } = self;
        sticky_insets.clone_from(&source.sticky_insets);
        *sticky_push = source.sticky_push;
        *backdrop_blur = source.backdrop_blur;
        *foreground_blur = source.foreground_blur;
        *corner_smoothing = source.corner_smoothing;
        *background = source.background;
        if !matches!(
            (box_decoration.as_ref(), source.box_decoration.as_ref()),
            (Some(a), Some(b)) if Arc::ptr_eq(a, b)
        ) {
            box_decoration.clone_from(&source.box_decoration);
        }
        *opacity = source.opacity;
        transform.clone_from(&source.transform);
        transform_origin.clone_from(&source.transform_origin);
        *runtime_transform = source.runtime_transform;
        *motion_transform = source.motion_transform;
        *raster_scale_correction = source.raster_scale_correction;
        *motion_opacity = source.motion_opacity;
        *overlay_plane = source.overlay_plane;
        if !matches!((scrollbar.as_ref(), source.scrollbar.as_ref()), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
        {
            scrollbar.clone_from(&source.scrollbar);
        }
        shadows.clone_from(&source.shadows);
        *border_radii = source.border_radii;
        *border = source.border;
        *outline_width = source.outline_width;
        *outline_offset = source.outline_offset;
        *outline_color = source.outline_color;
        *cursor = source.cursor;
        *flags = source.flags;
        if !matches!((text.as_ref(), source.text.as_ref()), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
        {
            text.clone_from(&source.text);
        }
        if !Arc::ptr_eq(text_runs, &source.text_runs) {
            text_runs.clone_from(&source.text_runs);
        }
        if !Arc::ptr_eq(selection_rects, &source.selection_rects) {
            selection_rects.clone_from(&source.selection_rects);
        }
        *text_color = source.text_color;
        *font_size = source.font_size;
        *font_weight = source.font_weight;
        *font_italic = source.font_italic;
        *letter_spacing = source.letter_spacing;
        *line_height = source.line_height;
        *wrap_text = source.wrap_text;
        *text_ellipsis = source.text_ellipsis;
        *text_max_lines = source.text_max_lines;
        *text_clip_lines = source.text_clip_lines;
        *text_selectable = source.text_selectable;
        *text_select_all = source.text_select_all;
        *text_align = source.text_align;
        *pointer_events = source.pointer_events;
        *z_index = source.z_index;
        if !matches!((font_family.as_ref(), source.font_family.as_ref()), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
        {
            font_family.clone_from(&source.font_family);
        }
        if !matches!((svg.as_ref(), source.svg.as_ref()), (Some(a), Some(b)) if Arc::ptr_eq(a, b)) {
            svg.clone_from(&source.svg);
        }
        if !matches!((vector_path.as_ref(), source.vector_path.as_ref()), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
        {
            vector_path.clone_from(&source.vector_path);
        }
        if !matches!((image.as_ref(), source.image.as_ref()), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
        {
            image.clone_from(&source.image);
        }
        if !matches!((widget.as_ref(), source.widget.as_ref()), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
        {
            widget.clone_from(&source.widget);
        }
        *intrinsic_size = source.intrinsic_size;
    }
}

impl Paint {
    /// Active crossfade on the presented picture, if any.
    pub fn picture_blend(&self) -> Option<&PictureBlend> {
        if let Some(svg) = &self.svg {
            svg.blend.as_deref()
        } else {
            self.image.as_ref().and_then(|img| img.blend.as_deref())
        }
    }

    /// Update only the presented picture handle. The underlying SVG tree or
    /// decoded bitmap and the immutable asset cache remain shared.
    pub fn set_picture_blend(&mut self, blend: Option<Arc<PictureBlend>>) {
        if let Some(svg) = &mut self.svg {
            Arc::make_mut(svg).blend = blend;
        } else if let Some(image) = &mut self.image {
            Arc::make_mut(image).blend = blend;
        }
    }

    /// Apply placement to the picture handle, sharing its decoded pixels or SVG tree.
    pub fn set_picture_placement(&mut self, placement: plico::ImagePlacement) {
        if let Some(svg) = &mut self.svg
            && svg.placement != placement
        {
            Arc::make_mut(svg).placement = placement;
        }
        if let Some(image) = &mut self.image
            && image.placement != placement
        {
            Arc::make_mut(image).placement = placement;
        }
    }

    /// Resolve the uncommon per-node scrollbar override without retaining the
    /// 120-byte default style in every node.
    #[must_use]
    pub fn scrollbar_style(&self) -> ScrollbarStyle {
        self.scrollbar.as_deref().copied().unwrap_or_default()
    }
}

/// Cascaded (pre-inherit) style: layout + declared paint.
#[derive(Clone, Default)]
pub struct CascadedStyle {
    /// Cascaded Taffy layout properties.
    pub layout: taffy::Style,
    /// Cascaded paint declarations before inheritance.
    pub paint: DeclaredPaint,
}

/// Fully resolved style for a node: taffy layout style + computed paint.
#[derive(Clone, Default)]
pub struct ComputedStyle {
    /// Final Taffy layout properties.
    pub layout: taffy::Style,
    /// Final inherited and host-enriched paint state.
    pub paint: Paint,
}

impl Default for Paint {
    fn default() -> Self {
        // CSS initial values at the root of the inheritance chain. These are
        // computed defaults, not "maybe declared" sentinels.
        DeclaredPaint::default().resolve(&InheritedPaint::default(), HostPaint::default())
    }
}

/// Build a uniform `Rect<LengthPercentage>` from a single px value.
pub(super) fn rect_lp_uniform(w: f32) -> taffy::Rect<taffy::LengthPercentage> {
    let l = taffy::LengthPercentage::length(w);
    taffy::Rect {
        top: l,
        right: l,
        bottom: l,
        left: l,
    }
}

/// Parse a CSS color: `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(r,g,b)`,
/// `rgba(r,g,b,a)`, and a small set of named colors.
pub fn parse_color(value: &str) -> Option<Color> {
    let v = value.trim();
    if let Some(h) = v.strip_prefix('#') {
        return parse_hex(h);
    }
    if let Some(rest) = v
        .strip_prefix("rgba(")
        .or_else(|| v.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        // Accept comma- OR space-separated, optional `/ alpha`:
        //   rgb(r,g,b) | rgb(r,g,b,a) | rgb(r g b) | rgb(r g b / a)
        let mut alpha = 1.0f32;
        let (rest, alpha_part) = match rest.split_once('/') {
            Some((rgb, a)) => (rgb, Some(a.trim())),
            None => (rest, None),
        };
        let parts: Vec<&str> = rest
            .split([',', ' '])
            .filter(|p| !p.trim().is_empty())
            .collect();
        let n: Vec<f32> = parts.iter().filter_map(|t| t.trim().parse().ok()).collect();
        let (r, g, b) = (*n.first()?, *n.get(1)?, *n.get(2)?);
        if let Some(a) = alpha_part {
            alpha = a.parse().unwrap_or(1.0);
        } else if let Some(a4) = n.get(3) {
            alpha = *a4;
        }
        return Some(Color::from_rgba8(
            r as u8,
            g as u8,
            b as u8,
            (alpha * 255.0) as u8,
        ));
    }
    named_color(v)
}

fn parse_hex(h: &str) -> Option<Color> {
    match h.len() {
        3 => {
            let r = u8::from_str_radix(&h[0..1].repeat(2), 16).ok()?;
            let g = u8::from_str_radix(&h[1..2].repeat(2), 16).ok()?;
            let b = u8::from_str_radix(&h[2..3].repeat(2), 16).ok()?;
            Some(Color::from_rgb8(r, g, b))
        }
        6 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok()?;
            let g = u8::from_str_radix(&h[2..4], 16).ok()?;
            let b = u8::from_str_radix(&h[4..6], 16).ok()?;
            Some(Color::from_rgb8(r, g, b))
        }
        8 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok()?;
            let g = u8::from_str_radix(&h[2..4], 16).ok()?;
            let b = u8::from_str_radix(&h[4..6], 16).ok()?;
            let a = u8::from_str_radix(&h[6..8], 16).ok()?;
            Some(Color::from_rgba8(r, g, b, a))
        }
        _ => None,
    }
}

fn named_color(name: &str) -> Option<Color> {
    let c = match name.to_ascii_lowercase().as_str() {
        "black" => Color::BLACK,
        "white" => Color::WHITE,
        "transparent" => Color::TRANSPARENT,
        "red" => Color::from_rgb8(0xff, 0x00, 0x00),
        "green" => Color::from_rgb8(0x00, 0x80, 0x00),
        "blue" => Color::from_rgb8(0x00, 0x00, 0xff),
        "yellow" => Color::from_rgb8(0xff, 0xff, 0x00),
        "cyan" | "aqua" => Color::from_rgb8(0x00, 0xff, 0xff),
        "magenta" | "fuchsia" => Color::from_rgb8(0xff, 0x00, 0xff),
        "gray" | "grey" => Color::from_rgb8(0x80, 0x80, 0x80),
        "orange" => Color::from_rgb8(0xff, 0xa5, 0x00),
        "purple" => Color::from_rgb8(0x80, 0x00, 0x80),
        "pink" => Color::from_rgb8(0xff, 0xc0, 0xcb),
        "lime" => Color::from_rgb8(0x00, 0xff, 0x00),
        "teal" => Color::from_rgb8(0x00, 0x80, 0x80),
        "navy" => Color::from_rgb8(0x00, 0x00, 0x80),
        "maroon" => Color::from_rgb8(0x80, 0x00, 0x00),
        "olive" => Color::from_rgb8(0x80, 0x80, 0x00),
        "silver" => Color::from_rgb8(0xc0, 0xc0, 0xc0),
        _ => return None,
    };
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::{Paint, StickyInsets};

    #[test]
    fn clone_from_copies_retained_sticky_state() {
        let mut target = Paint {
            sticky_insets: StickyInsets::new(Some(12.), None),
            sticky_push: false,
            ..Paint::default()
        };
        let source = Paint {
            sticky_insets: StickyInsets::new(Some(3.), Some(40.)),
            sticky_push: true,
            ..Paint::default()
        };

        target.clone_from(&source);

        assert_eq!(target.sticky_insets, source.sticky_insets);
        assert!(target.sticky_push);
    }
}
