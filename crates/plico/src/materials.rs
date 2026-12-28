//! Renderer-independent material declarations and reusable elevation tokens.
//! GPU resource ownership stays in the renderer. Enabled glass requires a backend
//! that supports WGSL backdrop effects (currently wgpu); disabled glass is opaque.
use crate::{BoxShadow, Color, Theme};

static LIQUID_GLASS: crate::ShaderAsset =
    crate::shader_asset!("../assets/materials/liquid_glass.wgsl")
        .prefilter_backdrop(128.)
        .builtin(crate::ShaderBuiltin::LiquidGlass);

static ACTION_ICON: crate::ShaderAsset =
    crate::shader_asset!("../assets/materials/action_icon.wgsl");

/// Embedded animated icon for glass actions.
#[doc(hidden)]
pub const fn action_icon_shader() -> &'static crate::ShaderAsset {
    &ACTION_ICON
}

/// Embedded material source for renderer validation and backend conformance tests.
/// Applications should normally use `Layout::material` instead of raw uniforms.
pub const fn liquid_glass_shader() -> crate::ShaderAsset {
    LIQUID_GLASS
}

/// Renderer inputs for a resolved, scene-backed glass surface.
pub struct GlassShaderSurface {
    pub blur_sigma: f32,
    pub outset: f32,
    pub animated: bool,
    pub values: [f32; 28],
}

/// Tone and size response of scene-backed glass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassStyle {
    /// Existing Plico parameter response, retained for source/visual compatibility.
    #[default]
    Custom,
    /// MyGO-inspired frosted controls and theme-adaptive panels.
    Regular,
    /// Regular glass that preserves visibility of the native window backdrop.
    Window,
    /// Lightly toned glass for imagery; foreground contrast is the caller's responsibility.
    Clear,
    /// Magnifying lens with a dispersive bevel and directional rim light.
    Lens,
    /// Clear glass with colored reflections sampled from above and below the pane.
    Reflection,
}

/// A scene-backed liquid glass material. Surface content is painted afterward,
/// so text and controls remain sharp. The container's radius supplies its shape.
///
/// ```
/// use plico::{DisplayPreferences, LiquidGlass};
///
/// let material = LiquidGlass::regular().follow_preferences(DisplayPreferences {
///     reduce_transparency: true,
///     ..DisplayPreferences::default()
/// });
/// assert!(!material.enabled);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiquidGlass {
    /// Tone/size response. Prefer the regular()/clear() presets for new surfaces.
    pub style: GlassStyle,
    /// Clear large panes without flattening small controls, in 0..=1.
    pub clarity: f32,
    /// Animate button hover and material-only press growth. Containers stay static.
    pub interactive: bool,
    pub enabled: bool,
    /// Blur amount in 0..=1.
    pub frost: f32,
    pub tint: Color,
    /// Amount of the tint in 0..=1, independent of content opacity.
    pub tint_opacity: f32,
    /// Edge displacement relative to the bevel width, in 0..=4.
    pub refraction: f32,
    pub saturation: f32,
    /// Lit hairline intensity in 0..=1.
    pub rim: f32,
    /// Curved edge width in logical pixels, capped to half the pane's short side.
    pub bevel: f32,
    pub animated: bool,
    /// Stops reflection animation without changing the material or its shape.
    pub reduce_motion: bool,
    /// Opaque replacement when enabled is false; no shader is declared.
    pub fallback: Color,
}

impl Default for LiquidGlass {
    fn default() -> Self {
        Self {
            style: GlassStyle::Custom,
            clarity: 0.,
            interactive: false,
            enabled: true,
            frost: 0.42,
            tint: Color::Literal(0xf9fcff),
            tint_opacity: 0.26,
            refraction: 1.6,
            saturation: 1.12,
            rim: 0.5,
            bevel: 48.,
            animated: false,
            reduce_motion: false,
            fallback: Color::Literal(0xf9fcff),
        }
    }
}

/// Parameters specific to one face of a glass control. Keeping these together
/// prevents mixing the uniforms of unrelated lenses, panels and controls.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum GlassFace {
    Pane {
        smoothing: f32,
        feedback: Option<[f32; 2]>,
    },
    Trigger,
    SelectPanel {
        opening: f32,
    },
    MorphPanel {
        frost: f32,
        expanded: bool,
    },
    ControlLens(f32),
    ClearButton {
        growth: [f32; 2],
        press: f32,
    },
    Group {
        vertical: bool,
        feedback: [f32; 2],
    },
    Droplet {
        separation: f32,
        grow: [f32; 2],
        shape: [f32; 3],
    },
}

impl GlassFace {
    /// Use the same contour for the refractive surface and the opaque fallback.
    pub fn smoothing(self) -> f32 {
        match self {
            Self::Pane { smoothing, .. } => smoothing,
            Self::MorphPanel { .. } => 1.,
            _ => 0.,
        }
    }
}

mod popup_list;
#[doc(hidden)]
pub use popup_list::{PopupList, PopupListPose};

mod popup_morph;
#[doc(hidden)]
pub use popup_morph::{PopupMorph, PopupMorphPose};

impl LiquidGlass {
    /// Tint a preset and use the same color as the opaque fallback when
    /// transparency is disabled. Other optical properties are preserved.
    pub fn tinted(mut self, color: Color, opacity: f32) -> Self {
        self.tint = color;
        self.tint_opacity = opacity;
        self.fallback = color;
        self
    }

    /// Native accessibility requests take precedence over material options.
    pub fn follow_preferences(mut self, preferences: crate::DisplayPreferences) -> Self {
        self.enabled &= !preferences.reduce_transparency;
        self.reduce_motion |= preferences.reduce_motion;
        self
    }

    /// Theme-adaptive frosted glass, following MyGO's size/clarity tone response.
    pub fn regular() -> Self {
        Self {
            style: GlassStyle::Regular,
            interactive: true,
            tint: Color::Panel,
            tint_opacity: 0.,
            saturation: 1.,
            rim: 0.35,
            bevel: 36.,
            fallback: Color::Panel,
            ..Self::default()
        }
    }
    /// Translucent panel for a native blurred window. Only in-app artwork is
    /// available to refract. Frost and tint control the veil over the desktop.
    pub fn window() -> Self {
        Self {
            style: GlassStyle::Window,
            ..Self::regular()
        }
    }

    /// Near-clear glass for photos/video. Text must supply its own contrast.
    pub fn clear() -> Self {
        Self {
            style: GlassStyle::Clear,
            ..Self::regular()
        }
    }

    /// Clear optical glass for refracting a detailed scene behind controls and panels.
    pub fn lens() -> Self {
        Self {
            style: GlassStyle::Lens,
            frost: 0.12,
            bevel: 18.,
            refraction: 0.8,
            rim: 0.65,
            ..Self::clear()
        }
    }

    /// Glass with a colored rim and inner glow that follow the live backdrop.
    pub fn reflection() -> Self {
        Self {
            style: GlassStyle::Reflection,
            refraction: 1.25,
            saturation: 1.35,
            rim: 0.9,
            bevel: 10.,
            ..Self::clear()
        }
    }

    /// Clamp finite values to supported ranges; non-finite values use defaults.
    pub fn validated(self) -> Self {
        let defaults = Self::default();
        let bounded = |value: f32, max: f32, fallback: f32| {
            if value.is_finite() {
                value.clamp(0., max)
            } else {
                fallback
            }
        };
        Self {
            clarity: bounded(self.clarity, 1., 0.),
            frost: bounded(self.frost, 1., defaults.frost),
            tint_opacity: bounded(self.tint_opacity, 1., defaults.tint_opacity),
            refraction: bounded(self.refraction, 4., defaults.refraction),
            saturation: bounded(self.saturation, 3., defaults.saturation),
            rim: bounded(self.rim, 1., defaults.rim),
            bevel: bounded(self.bevel, 128., defaults.bevel),
            ..self
        }
    }
    /// Resolve a glass surface using the same optical parameters as the
    /// built-in glass controls. The caller applies host preferences first.
    pub fn shader_surface(
        self,
        theme: &Theme,
        radius: f32,
        corner_smoothing: f32,
    ) -> GlassShaderSurface {
        self.resolve_face(
            theme,
            radius,
            GlassFace::Pane {
                smoothing: corner_smoothing,
                feedback: None,
            },
        )
    }

    /// Resolve the optics for a glass control, including normalized hover and press amounts.
    pub fn control_shader_surface(
        self,
        theme: &Theme,
        radius: f32,
        corner_smoothing: f32,
        hover: f32,
        press: f32,
    ) -> GlassShaderSurface {
        self.resolve_face(
            theme,
            radius,
            GlassFace::Pane {
                smoothing: corner_smoothing,
                feedback: Some([hover, press]),
            },
        )
    }

    #[doc(hidden)]
    pub fn resolve_face(self, theme: &Theme, radius: f32, face: GlassFace) -> GlassShaderSurface {
        use GlassFace::*;
        let options = self.validated();
        let animated = options.animated && !options.reduce_motion;
        let [red, green, blue] = theme.shader_rgb(options.tint);
        let style = match face {
            Trigger => 4.,
            SelectPanel { .. } | MorphPanel { .. } => 5.,
            ClearButton { .. } | Group { .. } => 6.,
            ControlLens(_) => 7.,
            Pane { .. } | Droplet { .. } => match options.style {
                GlassStyle::Custom => 0.,
                GlassStyle::Regular | GlassStyle::Window => 1.,
                GlassStyle::Clear => 2.,
                GlassStyle::Lens => 3.,
                GlassStyle::Reflection => 8.,
            },
        };
        let amounts = match face {
            ClearButton { press, .. } => [0., press],
            Pane {
                feedback: Some(feedback),
                ..
            }
            | Group { feedback, .. }
                if options.interactive =>
            {
                feedback
            }
            _ => [0.; 2],
        };
        let outset = match face {
            MorphPanel { .. } | Droplet { .. } => 44.,
            ClearButton { .. } | Group { .. } => 36.,
            SelectPanel { .. } => 28.,
            Trigger => 18.,
            // A fixed two-DIP canvas margin encloses MyGO's 1.1/0.45-DIP growth.
            Pane {
                feedback: Some(_), ..
            } if options.interactive => 2.,
            // Like MyGO's effect quad, leave room for edge coverage outside the pane.
            Pane { .. } if radius > 0. => 1.,
            _ => 0.,
        };
        let max_sigma = match face {
            SelectPanel { .. } | MorphPanel { .. } => 5.,
            _ => match options.style {
                GlassStyle::Custom => 0.6 + options.frost * 5.,
                GlassStyle::Regular | GlassStyle::Window => 10. * options.frost / 0.42,
                GlassStyle::Clear | GlassStyle::Lens => options.frost / 0.42,
                GlassStyle::Reflection => 6.,
            },
        };
        let (separation, grow, geometry) = match face {
            Droplet {
                separation,
                grow,
                shape,
            } => (separation, grow, shape),
            ClearButton { growth: [x, y], .. } => (0., [0.; 2], [x, y, 0.]),
            _ => (0., [0.; 2], [0.; 3]),
        };
        let clarity = match face {
            SelectPanel { opening } => opening,
            MorphPanel { frost, .. } => frost,
            _ => options.clarity,
        };
        // The shader reserves this word for per-face data. Regular panes
        // use it for composition over the native window backdrop.
        let detail = match face {
            Pane { .. } if options.style == GlassStyle::Window => 1.,
            ControlLens(press) => press,
            MorphPanel { expanded, .. } => f32::from(expanded),
            Group { vertical, .. } => {
                if vertical {
                    -2.
                } else {
                    -1.
                }
            }
            _ => 0.,
        };
        GlassShaderSurface {
            blur_sigma: max_sigma,
            outset,
            animated,
            values: [
                radius,
                options.frost,
                options.tint_opacity,
                f32::from(animated),
                options.refraction,
                options.saturation,
                options.rim,
                options.bevel,
                red,
                green,
                blue,
                separation,
                face.smoothing(),
                style,
                clarity,
                f32::from(theme.surface_brightness() / 255. < 0.5),
                amounts[0],
                amounts[1],
                outset - grow[0],
                outset - grow[1],
                max_sigma,
                1.,
                if matches!(face, MorphPanel { .. }) {
                    2.
                } else {
                    0.
                },
                detail,
                f32::from(matches!(face, Droplet { .. })),
                geometry[0],
                geometry[1],
                geometry[2],
            ],
        }
    }
}

/// A reusable pair of outer shadows. Ambient is painted first, contact second.
/// Neither shadow darkens the pane interior. Override the colors or individual
/// BoxShadow values when the application's visual language calls for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Elevation {
    pub contact: Option<BoxShadow>,
    pub ambient: Option<BoxShadow>,
}
impl Elevation {
    /// A single shadow with no ambient lobe.
    pub const fn contact(shadow: BoxShadow) -> Self {
        Self {
            contact: Some(shadow),
            ambient: None,
        }
    }

    pub const NONE: Self = Self {
        contact: None,
        ambient: None,
    };
    pub const SUBTLE: Self = Self::contact(BoxShadow::new([0., 1.], 6., 0.06));
    pub const CONTROL: Self = Self {
        contact: Some(BoxShadow::new([0., 1.], 3., 0.12)),
        ambient: Some(BoxShadow::new([0., 4.], 10., 0.14).spread(-2.)),
    };
    pub const PANEL: Self = Self {
        contact: Some(BoxShadow::new([0., 2.], 6., 0.11).spread(-2.)),
        ambient: Some(
            BoxShadow::new([0., 10.], 24., 0.16)
                .spread(-6.)
                .color(Color::Literal(0x344d63)),
        ),
    };
    pub const FLOATING: Self = Self {
        contact: Some(BoxShadow::new([0., 1.], 3., 0.06)),
        ambient: Some(BoxShadow::new([0., 12.], 32., 0.12).spread(-4.)),
    };
    #[doc(hidden)]
    pub const LIQUID_POPUP: Self = Self {
        contact: Some(BoxShadow::new([0., 3.], 5., 0.045)),
        ambient: Some(BoxShadow::new([0., 20.], 24., 0.105)),
    };

    pub const OVERLAY: Self = Self {
        contact: Some(BoxShadow::new([0., 1.], 3., 0.07)),
        ambient: Some(BoxShadow::new([0., 16.], 40., 0.14).spread(-6.)),
    };
}

/// Side whose scene pixels receive the strongest progressive blur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollEdgeSide {
    Top,
    Bottom,
    Left,
    Right,
}
/// App-local scene blur/tint. Does not read desktop or other-window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropBlur {
    pub radius: f32,
    pub tint: Color,
    pub tint_opacity: f32,
}
impl Default for BackdropBlur {
    fn default() -> Self {
        Self {
            radius: 8.,
            tint: Color::Literal(0xffffff),
            tint_opacity: 0.,
        }
    }
}
impl BackdropBlur {
    pub fn validated(self) -> Self {
        Self {
            radius: if self.radius.is_finite() {
                self.radius.clamp(0., 64.)
            } else {
                8.
            },
            tint_opacity: if self.tint_opacity.is_finite() {
                self.tint_opacity.clamp(0., 1.)
            } else {
                0.
            },
            ..self
        }
    }
}
static BACKDROP_BLUR: crate::ShaderAsset =
    crate::shader_asset!("../assets/materials/backdrop_blur.wgsl").prefilter_backdrop(128.);
/// Shared source for renderer and managed compatibility entry points.
pub const fn backdrop_blur_shader() -> crate::ShaderAsset {
    BACKDROP_BLUR
}
impl BackdropBlur {
    /// Resolve the shared blur shader and its uniform or edge-specific parameters.
    pub fn shader_surface(
        self,
        theme: &Theme,
        edge: Option<ScrollEdgeSide>,
    ) -> (crate::ShaderAsset, [f32; 8]) {
        let options = self.validated();
        let [red, green, blue] = theme.shader_rgb(options.tint);
        let mode = match edge {
            None => 0.,
            Some(ScrollEdgeSide::Top) => 1.,
            Some(ScrollEdgeSide::Bottom) => 2.,
            Some(ScrollEdgeSide::Left) => 3.,
            Some(ScrollEdgeSide::Right) => 4.,
        };
        (
            BACKDROP_BLUR.prefilter_backdrop(options.radius),
            [
                options.radius,
                mode,
                options.tint_opacity,
                0.,
                red,
                green,
                blue,
                0.,
            ],
        )
    }
}
