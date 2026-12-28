/// Static labels and numeric business IDs require no per-frame String allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Static(&'static str),
    Number(u64),
}
impl From<&'static str> for Key {
    #[inline(always)]
    fn from(key: &'static str) -> Self {
        Self::Static(key)
    }
}
impl From<u64> for Key {
    #[inline(always)]
    fn from(key: u64) -> Self {
        Self::Number(key)
    }
}
impl From<usize> for Key {
    #[inline(always)]
    fn from(key: usize) -> Self {
        Self::Number(key as u64)
    }
}

#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Color {
    Literal(u32),
    Foreground,
    Surface,
    Accent,
    OnAccent,
    Muted,
    Panel,
    Control,
    Selection,
    Border,
    ControlHover,
    ControlPressed,
    AccentHover,
    AccentPressed,
    Focus,
    /// A good or complete state, as a meter below its warning level.
    Success,
    /// A level that calls for attention, as a meter at its warning level.
    Warning,
    /// A level that needs action, as a meter at its critical level.
    Danger,
    /// Informational state, independent of the interactive accent.
    Info,
    /// Straight-alpha sRGB literal in CSS `0xRRGGBBAA` order.
    Rgba(u32),
}
impl Color {
    /// Create a straight-alpha sRGB color from 8-bit channels.
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        let rgba = u32::from_be_bytes([red, green, blue, alpha]);
        if alpha == 255 {
            Self::Literal(rgba >> 8)
        } else {
            Self::Rgba(rgba)
        }
    }
    /// Scale the alpha channel of a literal sRGB or RGBA color by `alpha` in `0..=1`.
    /// For semantic theme tokens, resolve through [`crate::Theme::with_alpha`].
    pub fn with_alpha(self, alpha: f32) -> Self {
        let rgba = match self {
            Self::Literal(rgb) => (rgb << 8) | 255,
            Self::Rgba(rgba) => rgba,
            token => return token,
        };
        let [r, g, b, a] = rgba.to_be_bytes();
        Self::rgba(r, g, b, (f32::from(a) * alpha.clamp(0., 1.)).round() as u8)
    }
}
/// Logical corner radii in clockwise order, starting at the top left.
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CornerRadii {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}
impl CornerRadii {
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }
    pub const fn uniform(radius: f32) -> Self {
        Self::new(radius, radius, radius, radius)
    }
    pub const fn top(radius: f32) -> Self {
        Self::new(radius, radius, 0., 0.)
    }
    pub const fn bottom(radius: f32) -> Self {
        Self::new(0., 0., radius, radius)
    }
    pub const fn left(radius: f32) -> Self {
        Self::new(radius, 0., 0., radius)
    }
    pub const fn right(radius: f32) -> Self {
        Self::new(0., radius, radius, 0.)
    }
    pub fn valid(self) -> bool {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
    }
}

mod bezier;
pub use bezier::CubicBezier;

/// Timing curve an animation maps its progress through, as CSS's do
/// (MyGO's Easing). `sample` is exact and `slope` its derivative, for
/// handing momentum on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
    /// Constant velocity.
    Linear,
    /// Cubic acceleration.
    EaseIn,
    /// Cubic deceleration.
    #[default]
    EaseOut,
    /// Symmetric cubic acceleration and deceleration.
    EaseInOut,
    /// A critically damped step normalized to reach its target at the deadline.
    CriticallyDamped,
    CubicBezier(CubicBezier),
    /// Traverse the given curve forwards and backwards in one duration.
    Bounce(&'static Easing),
}
impl Easing {
    // Fit a critically damped step to NumberFlow's transform curve. Normalize
    // the finite tail so both the sample and the slope use the same duration.
    fn damped(progress: f64) -> (f64, f64) {
        const RATE: f64 = 10.35;
        let t = RATE * progress;
        let decay = (-t).exp();
        let norm = 1. - (-RATE).exp() * (1. + RATE);
        ((1. - decay * (1. + t)) / norm, RATE * t * decay / norm)
    }

    /// Construct a CSS cubic Bézier curve with validated control points.
    pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self::CubicBezier(CubicBezier::try_from([x1, y1, x2, y2]).expect("invalid timing curve"))
    }
    /// Map loop progress in 0..=1 through the curve.
    pub fn sample(self, progress: f64) -> f64 {
        let progress = progress.clamp(0., 1.);
        match self {
            Self::Bounce(curve) => curve.sample(1. - (2. * progress - 1.).abs()),
            Self::CubicBezier(curve) => curve.sample(progress),
            Self::CriticallyDamped => Self::damped(progress).0,
            Self::Linear => progress,
            Self::EaseIn => progress.powi(3),
            Self::EaseOut => 1. - (1. - progress).powi(3),
            Self::EaseInOut if progress < 0.5 => 4. * progress.powi(3),
            Self::EaseInOut => 1. - (-2. * progress + 2.).powi(3) / 2.,
        }
    }
    /// Exact derivative of [`Self::sample`], used to preserve visible velocity
    /// when an easing curve hands off to a spring.
    pub fn slope(self, progress: f64) -> f64 {
        let progress = progress.clamp(0., 1.);
        match self {
            Self::Bounce(curve) if progress < 0.5 => 2. * curve.slope(2. * progress),
            Self::Bounce(curve) => -2. * curve.slope(2. - 2. * progress),
            Self::CubicBezier(curve) => curve.slope(progress),
            Self::CriticallyDamped => Self::damped(progress).1,
            Self::Linear => 1.,
            Self::EaseIn => 3. * progress.powi(2),
            Self::EaseOut => 3. * (1. - progress).powi(2),
            Self::EaseInOut if progress < 0.5 => 12. * progress.powi(2),
            Self::EaseInOut => 12. * (1. - progress).powi(2),
        }
    }
}

/// Shared timing presets for interaction feedback and property transitions.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    None,
    Quick,
    #[default]
    Smooth,
    Emphasized,
}
impl Motion {
    pub const fn duration_ms(self) -> u16 {
        match self {
            Self::None => 0,
            Self::Quick => 140,
            Self::Smooth => 240,
            Self::Emphasized => 360,
        }
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}

/// How a scrollport comes to rest at its descendants' marked positions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Snap {
    #[default]
    None,
    Mandatory,
    Proximity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
}
/// Portable generic font choice; Default uses the configured window family.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FontFamily {
    #[default]
    Default,
    SansSerif,
    Serif,
    Monospace,
}
impl FontFamily {
    pub fn is_default(&self) -> bool {
        *self == Self::Default
    }
}
/// Box shadow parameters. Blur uses CSS/MyGO radius semantics (sigma = blur / 2).
/// Outer shadows exclude the node interior; inset shadows stay inside its contour.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoxShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
    pub opacity: f32,
}
impl BoxShadow {
    /// A black shadow offset from the face, with no spread.
    pub const fn new([offset_x, offset_y]: [f32; 2], blur: f32, opacity: f32) -> Self {
        Self {
            offset_x,
            offset_y,
            blur,
            spread: 0.,
            color: Color::Literal(0),
            opacity,
        }
    }

    pub const fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub const fn spread(mut self, spread: f32) -> Self {
        self.spread = spread;
        self
    }

    pub fn valid(self) -> bool {
        [self.offset_x, self.offset_y, self.spread]
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 16384.)
            && self.blur.is_finite()
            && (0. ..=128.).contains(&self.blur)
            && self.opacity.is_finite()
            && (0. ..=1.).contains(&self.opacity)
    }
}
/// A styled UTF-8 range within one shaped paragraph. Later spans override earlier ones.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TextSpan {
    pub range: std::ops::Range<usize>,
    pub weight: u16,
    pub italic: bool,
    /// Font size as a percentage of the paragraph size. None inherits the paragraph size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_percent: Option<u16>,
    /// Draw a line through the glyphs in this span.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strikethrough: bool,
    pub color: Option<Color>,
}
impl TextSpan {
    /// Style a byte range, inheriting the paragraph size and optional foreground.
    pub fn new(range: std::ops::Range<usize>, weight: u16, color: Option<Color>) -> Self {
        Self {
            range,
            weight,
            color,
            italic: false,
            strikethrough: false,
            font_size_percent: None,
        }
    }

    pub fn valid_for(&self, text: &str) -> bool {
        text.get(self.range.clone()).is_some()
            && (1..=1000).contains(&self.weight)
            && self.font_size_percent != Some(0)
    }
}

/// The three states of a checkbox. Activating Mixed selects it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    #[default]
    Off,
    On,
    Mixed,
}
