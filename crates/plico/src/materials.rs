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
#[derive(Clone, Copy)]
pub(crate) enum GlassFace {
    Trigger,
    SelectPanel,
    MorphPanel,
    ControlLens(f32),
    ClearButton { growth: [f32; 2], press: f32 },
    Group(bool),
}

#[derive(Clone, Copy, Default)]
struct Droplet {
    separation: f32,
    grow: [f32; 2],
    shape: [f32; 3],
}

mod popup_list;
#[doc(hidden)]
pub use popup_list::{PopupList, PopupListPose};

mod popup_morph;
#[doc(hidden)]
pub use popup_morph::{PopupMorph, PopupMorphPose};

impl LiquidGlass {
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
        self.validated().resolve_surface(
            theme,
            [0.; 2],
            [radius, corner_smoothing],
            None,
            None,
            None,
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
        self.validated().resolve_surface(
            theme,
            [0.; 2],
            [radius, corner_smoothing],
            Some([hover, press]),
            None,
            None,
        )
    }

    /// Resolve the trigger and panel faces of an attached, stretched glass menu.
    #[doc(hidden)]
    pub fn popup_shader_surfaces(self, theme: &Theme, radii: [f32; 2]) -> [GlassShaderSurface; 2] {
        let glass = self.validated();
        [GlassFace::Trigger, GlassFace::SelectPanel].map(|face| {
            let radius = if matches!(face, GlassFace::Trigger) {
                radii[0]
            } else {
                radii[1]
            };
            glass.resolve_surface(theme, [0.; 2], [radius, 0.], None, None, Some(face))
        })
    }

    #[doc(hidden)]
    pub fn popup_morph_surface(self, theme: &Theme, radius: f32) -> GlassShaderSurface {
        self.validated().resolve_surface(
            theme,
            [0.; 2],
            [radius, 1.],
            None,
            None,
            Some(GlassFace::MorphPanel),
        )
    }

    #[doc(hidden)]
    pub fn button_group_shader_surface(
        self,
        theme: &Theme,
        radius: f32,
        vertical: bool,
        feedback: [f32; 2],
    ) -> GlassShaderSurface {
        self.validated().resolve_surface(
            theme,
            [0.; 2],
            [radius, 0.],
            Some(feedback),
            None,
            Some(GlassFace::Group(vertical)),
        )
    }

    #[doc(hidden)]
    pub fn clear_button_shader_surface(
        self,
        theme: &Theme,
        radius: f32,
        growth: [f32; 2],
        press: f32,
    ) -> GlassShaderSurface {
        self.validated().resolve_surface(
            theme,
            [0.; 2],
            [radius, 0.],
            None,
            None,
            Some(GlassFace::ClearButton { growth, press }),
        )
    }

    /// Resolve a deformable slider or switch lens.
    #[doc(hidden)]
    pub fn control_lens_shader_surface(
        self,
        theme: &Theme,
        radius: f32,
        deformation: f32,
    ) -> GlassShaderSurface {
        self.validated().resolve_surface(
            theme,
            [0.; 2],
            [radius, 0.],
            None,
            None,
            Some(GlassFace::ControlLens(deformation)),
        )
    }

    /// Resolve the connected lenses of a glass action control.
    #[doc(hidden)]
    pub fn droplet_shader_surface(
        self,
        theme: &Theme,
        separation: f32,
        grow: [f32; 2],
        shape: [f32; 3],
    ) -> GlassShaderSurface {
        self.validated().resolve_surface(
            theme,
            [0.; 2],
            [24., 0.],
            None,
            Some(Droplet {
                separation,
                grow,
                shape,
            }),
            None,
        )
    }

    fn resolve_surface(
        self,
        theme: &Theme,
        _viewport: [f32; 2],
        [radius, corner_smoothing]: [f32; 2],
        feedback: Option<[f32; 2]>,
        droplet: Option<Droplet>,
        face: Option<GlassFace>,
    ) -> GlassShaderSurface {
        let options = self;
        let animated = options.animated && !options.reduce_motion;
        let tint = theme.resolve(options.tint);
        let surface = theme.surface;
        let brightness = (((surface >> 16) & 255) as f32 * 0.2126
            + ((surface >> 8) & 255) as f32 * 0.7152
            + (surface & 255) as f32 * 0.0722)
            / 255.;
        let style = match face {
            Some(GlassFace::Trigger) => 4.,
            Some(GlassFace::SelectPanel | GlassFace::MorphPanel) => 5.,
            Some(GlassFace::ClearButton { .. } | GlassFace::Group(_)) => 6.,
            Some(GlassFace::ControlLens(_)) => 7.,
            None => match options.style {
                GlassStyle::Custom => 0.,
                GlassStyle::Regular | GlassStyle::Window => 1.,
                GlassStyle::Clear => 2.,
                GlassStyle::Lens => 3.,
                GlassStyle::Reflection => 8.,
            },
        };
        let feedback = feedback.filter(|_| options.interactive);
        let amounts = match face {
            Some(GlassFace::ClearButton { press, .. }) => [0., press],
            _ => feedback.unwrap_or([0.; 2]),
        };
        let optics = droplet.unwrap_or_default();
        // A fixed two-DIP canvas margin encloses MyGO's 1.1/0.45-DIP growth.
        let outset = if matches!(face, Some(GlassFace::MorphPanel)) || droplet.is_some() {
            44.
        } else if matches!(
            face,
            Some(GlassFace::ClearButton { .. } | GlassFace::Group(_))
        ) {
            36.
        } else if matches!(face, Some(GlassFace::SelectPanel)) {
            28.
        } else if matches!(face, Some(GlassFace::Trigger)) {
            18.
        } else if feedback.is_some() {
            2.
        } else if radius > 0. && face.is_none() {
            // Like MyGO's effect quad, leave room for edge coverage outside the pane.
            1.
        } else {
            0.
        };
        let max_sigma = if matches!(face, Some(GlassFace::SelectPanel | GlassFace::MorphPanel)) {
            5.
        } else {
            match options.style {
                GlassStyle::Custom => 0.6 + options.frost * 5.,
                GlassStyle::Regular | GlassStyle::Window => 10. * options.frost / 0.42,
                GlassStyle::Clear | GlassStyle::Lens => options.frost / 0.42,
                GlassStyle::Reflection => 6.,
            }
        };
        let face_geometry = match face {
            Some(GlassFace::ClearButton { growth: [x, y], .. }) => [x, y, 0.],
            _ => optics.shape,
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
                ((tint >> 16) & 255) as f32 / 255.,
                ((tint >> 8) & 255) as f32 / 255.,
                (tint & 255) as f32 / 255.,
                optics.separation,
                corner_smoothing,
                style,
                match face {
                    Some(GlassFace::SelectPanel | GlassFace::MorphPanel) => 0.,
                    _ => options.clarity,
                },
                f32::from(brightness < 0.5),
                amounts[0],
                amounts[1],
                outset - optics.grow[0],
                outset - optics.grow[1],
                max_sigma,
                1.,
                match face {
                    Some(GlassFace::MorphPanel) => 2.,
                    _ => 0.,
                },
                match face {
                    // Face-specific parameter. Regular panes reserve it for
                    // composition over a native window backdrop.
                    None if options.style == GlassStyle::Window && droplet.is_none() => 1.,
                    Some(GlassFace::ControlLens(press)) => press,
                    Some(GlassFace::Group(vertical)) => {
                        if vertical {
                            -2.
                        } else {
                            -1.
                        }
                    }
                    _ => 0.,
                },
                f32::from(droplet.is_some()),
                face_geometry[0],
                face_geometry[1],
                face_geometry[2],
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
const fn shadow(y: f32, blur: f32, spread: f32, opacity: f32, color: u32) -> BoxShadow {
    BoxShadow {
        offset_x: 0.,
        offset_y: y,
        blur,
        spread,
        opacity,
        color: Color::Literal(color),
    }
}
impl Elevation {
    pub const NONE: Self = Self {
        contact: None,
        ambient: None,
    };
    pub const SUBTLE: Self = Self {
        contact: Some(shadow(1., 6., 0., 0.06, 0)),
        ambient: None,
    };
    pub const CONTROL: Self = Self {
        contact: Some(shadow(1., 3., 0., 0.12, 0)),
        ambient: Some(shadow(4., 10., -2., 0.14, 0)),
    };
    pub const PANEL: Self = Self {
        contact: Some(shadow(2., 6., -2., 0.11, 0)),
        ambient: Some(shadow(10., 24., -6., 0.16, 0x344d63)),
    };
    pub const FLOATING: Self = Self {
        contact: Some(shadow(1., 3., 0., 0.06, 0)),
        ambient: Some(shadow(12., 32., -4., 0.12, 0)),
    };
    #[doc(hidden)]
    pub const LIQUID_POPUP: Self = Self {
        contact: Some(shadow(3., 5., 0., 0.045, 0)),
        ambient: Some(shadow(20., 24., 0., 0.105, 0)),
    };

    pub const OVERLAY: Self = Self {
        contact: Some(shadow(1., 3., 0., 0.07, 0)),
        ambient: Some(shadow(16., 40., -6., 0.14, 0)),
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
        let tint = theme.resolve(options.tint);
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
                ((tint >> 16) & 255) as f32 / 255.,
                ((tint >> 8) & 255) as f32 / 255.,
                (tint & 255) as f32 / 255.,
                0.,
            ],
        )
    }
}
