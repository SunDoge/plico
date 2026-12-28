//! Typed script values used by native setters. Keep type conversion on the Rust side.
use super::UiColor;
use plico::{
    BoxSizing, CursorStyle, Direction, Easing, GlassStyle, GridFlow, Position, Snap, Track,
    TrackSize,
};
use plico_tree::widgets::ScrollAxis;
use tyle::Tyle;

pub(super) fn length(value: f32) -> bool {
    value.is_finite() && value >= 0.
}

pub(super) fn positive(value: f32) -> bool {
    value.is_finite() && value > 0.
}

pub(super) fn unit(value: f32) -> bool {
    (0.0..=1.0).contains(&value)
}

pub(super) trait Native {
    type Output<'a>
    where
        Self: 'a;
    fn native(&self) -> Self::Output<'_>;
}

macro_rules! scalars {
    ($($ty:ty),*) => {
        $(impl Native for $ty {
            type Output<'a> = Self;
            fn native(&self) -> Self { *self }
        })*
    }
}
scalars!(f32, bool, u8, u16, i16);

impl Native for String {
    type Output<'a> = &'a str;
    fn native(&self) -> &str {
        self
    }
}

#[derive(Tyle)]
pub(crate) struct UiEdges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl UiEdges {
    fn sides(&self) -> [f32; 4] {
        [self.top, self.right, self.bottom, self.left]
    }
    pub(super) fn native<T: Copy + From<f32>>(&self) -> plico::Edges<T> {
        self.sides().map(T::from).into()
    }
    pub(super) fn all(&self, check: fn(f32) -> bool) -> bool {
        self.sides().into_iter().all(check)
    }
}

#[derive(Tyle)]
pub(crate) enum UiElevation {
    None,
    Subtle,
    Control,
    Panel,
    Floating,
    LiquidPopup,
    Overlay,
}
impl UiElevation {
    pub(super) fn native(&self) -> plico::Elevation {
        use plico::Elevation;
        match self {
            Self::None => Elevation::NONE,
            Self::Subtle => Elevation::SUBTLE,
            Self::Control => Elevation::CONTROL,
            Self::Panel => Elevation::PANEL,
            Self::Floating => Elevation::FLOATING,
            Self::LiquidPopup => Elevation::LIQUID_POPUP,
            Self::Overlay => Elevation::OVERLAY,
        }
    }
}

ui_enum!(UiBoxSizing => BoxSizing { BorderBox, ContentBox });
ui_enum!(UiDirection => Direction { Ltr, Rtl });
ui_enum!(UiPosition => Position { Static, Relative, Absolute });
ui_enum!(UiGridFlow => GridFlow { Row, Column, RowDense, ColumnDense });
ui_enum!(UiAxis => ScrollAxis { Vertical, Horizontal });
ui_enum!(UiSnap => Snap { None, Mandatory, Proximity });
ui_enum!(UiCursor => CursorStyle { Default, Pointer, Text, Crosshair, Move, Wait, NotAllowed, EwResize, NsResize, Grab, Grabbing, Hidden });
ui_enum!(UiEase => Easing { Linear, EaseIn, EaseOut, EaseInOut, CriticallyDamped });
ui_enum!(UiTrackSize => TrackSize { Auto, MinContent, MaxContent, Px(value:f32), Percent(value:f32), Fr(value:f32) });

#[derive(Tyle, Clone, Copy)]
pub(crate) enum UiTrack {
    Auto,
    MinContent,
    MaxContent,
    Px(f32),
    Percent(f32),
    Fr(f32),
    MinMax { min: UiTrackSize, max: UiTrackSize },
    FitContent(f32),
}

impl UiTrack {
    pub(super) fn native(&self) -> Track {
        match *self {
            Self::Auto => Track::Auto,
            Self::MinContent => Track::MinContent,
            Self::MaxContent => Track::MaxContent,
            Self::Px(v) => Track::Px(v),
            Self::Percent(v) => Track::Percent(v),
            Self::Fr(v) => Track::Fr(v),
            Self::MinMax { min, max } => Track::MinMax(min.native(), max.native()),
            Self::FitContent(v) => Track::FitContent(v.into()),
        }
    }
}

impl Native for Vec<UiTrack> {
    type Output<'a> = std::iter::Map<std::slice::Iter<'a, UiTrack>, fn(&UiTrack) -> Track>;
    fn native(&self) -> Self::Output<'_> {
        self.iter().map(UiTrack::native)
    }
}

#[derive(Tyle, Clone, Copy)]
pub(crate) enum UiAnimation {
    Smooth,
    Snappy,
    Bouncy,
    Tween { milliseconds: u32, ease: UiEase },
    Spring { milliseconds: u32, bounce: f32 },
}

impl UiAnimation {
    pub(super) fn valid(&self) -> bool {
        match self {
            Self::Spring { bounce, .. } => bounce.abs() < 1.,
            Self::Tween { milliseconds, .. } => *milliseconds > 0,
            _ => true,
        }
    }
    pub(super) fn native(&self) -> plico::Animation {
        use plico::Animation;
        use std::time::Duration;
        match *self {
            Self::Smooth => Animation::SMOOTH,
            Self::Snappy => Animation::SNAPPY,
            Self::Bouncy => Animation::BOUNCY,
            Self::Tween { milliseconds, ease } => {
                Animation::tween(Duration::from_millis(milliseconds.into()), ease.native())
            }
            Self::Spring {
                milliseconds,
                bounce,
            } => Animation::spring(plico::SpringOptions::perceptual(
                Duration::from_millis(milliseconds.into()),
                bounce.into(),
            )),
        }
    }
}

#[derive(Tyle, Clone, Copy)]
pub(crate) struct UiRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl UiRect {
    pub(super) fn native(&self) -> [f32; 4] {
        [self.x, self.y, self.width, self.height]
    }
    pub(super) fn bounds(&self) -> plico::drawing::Rect {
        let [x, y, w, h] = self.native().map(f64::from);
        plico::drawing::Rect::new(x, y, x + w, y + h)
    }
}

ui_enum!(UiGlassStyle => GlassStyle { Custom, Regular, Window, Clear, Lens, Reflection });

#[derive(Tyle, Clone, Copy)]
pub(crate) struct UiGlassOptions {
    style: UiGlassStyle,
    clarity: f32,
    interactive: bool,
    enabled: bool,
    frost: f32,
    tint: UiColor,
    tint_opacity: f32,
    refraction: f32,
    saturation: f32,
    rim: f32,
    bevel: f32,
    animated: bool,
    reduce_motion: bool,
    fallback: UiColor,
}

#[derive(Tyle, Clone, Copy)]
pub(crate) enum UiGlass {
    Regular,
    Clear,
    Lens,
    Window,
    Reflection,
    Custom(UiGlassOptions),
}
impl UiGlass {
    pub(super) fn native(&self) -> plico::LiquidGlass {
        use plico::LiquidGlass;
        match self {
            Self::Regular => LiquidGlass::regular(),
            Self::Clear => LiquidGlass::clear(),
            Self::Lens => LiquidGlass::lens(),
            Self::Window => LiquidGlass::window(),
            Self::Reflection => LiquidGlass::reflection(),
            Self::Custom(options) => LiquidGlass {
                style: options.style.native(),
                clarity: options.clarity,
                interactive: options.interactive,
                enabled: options.enabled,
                frost: options.frost,
                tint: options.tint.native(),
                tint_opacity: options.tint_opacity,
                refraction: options.refraction,
                saturation: options.saturation,
                rim: options.rim,
                bevel: options.bevel,
                animated: options.animated,
                reduce_motion: options.reduce_motion,
                fallback: options.fallback.native(),
            }
            .validated(),
        }
    }
}

#[cfg(feature = "compiler")]
pub(crate) fn value_types(public: bool) -> String {
    macro_rules! declarations {
        ($($ty:ty),+) => {
            if public {[$(<$ty>::public_declaration()),+]} else {[$(<$ty>::declaration()),+]}
        };
    }
    declarations!(
        UiEdges,
        UiElevation,
        UiBoxSizing,
        UiDirection,
        UiPosition,
        UiGridFlow,
        UiAxis,
        UiSnap,
        UiCursor,
        UiEase,
        UiTrackSize,
        UiTrack,
        UiAnimation,
        UiRect,
        UiGlassStyle,
        UiGlassOptions,
        UiGlass,
        super::rich_text::UiTextSpan,
        super::rich_text::UiHighlight,
        super::rich_text::UiLink
    )
    .join("\n")
}
