//! Visual and layout styling values for owned builders.
//!
//! Defaults follow Plico's continuous-corner convention (`corner_smoothing = 1.0`).

pub use plico::{
    AUTO, Align, BoxSizing, Color, CursorStyle, Edges, Elevation, FrameTime, Justify, Length,
    LiquidGlass, Metrics, Position, Theme, fr, px,
};

/// Resolved peniko RGBA color helper from a Plico theme token.
#[inline]
pub fn resolve_color(theme: &Theme, color: Color) -> peniko::Color {
    let packed = theme.resolve_rgba(color);
    let r = ((packed >> 24) & 0xFF) as u8;
    let g = ((packed >> 16) & 0xFF) as u8;
    let b = ((packed >> 8) & 0xFF) as u8;
    let a = (packed & 0xFF) as u8;
    peniko::Color::from_rgba8(r, g, b, a)
}

/// Flex direction for container widgets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlexDirection {
    #[default]
    Column,
    ColumnReverse,
    Row,
    RowReverse,
}

/// Owned visual & layout style carried by container and control builders.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxStyle {
    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Length,
    pub max_height: Length,
    pub padding: Edges<f32>,
    pub margin: Edges<Length>,
    pub box_sizing: BoxSizing,
    pub aspect_ratio: Option<f32>,
    pub gap: f32,
    pub grow: f32,
    pub shrink: f32,
    pub wrap: bool,
    pub direction: plico::Direction,
    pub align: Option<Align>,
    pub justify: Option<Justify>,
    pub background: Option<Color>,
    pub hover_background: Option<Color>,
    pub pressed_background: Option<Color>,
    pub border_width: f32,
    pub border_color: Option<Color>,
    pub radius: f32,
    /// Continuous corner smoothing in `0.0..=1.0`. Plico defaults to `1.0`.
    pub corner_smoothing: f32,
    pub position: Position,
    pub inset_left: Length,
    pub inset_right: Length,
    pub inset_top: Length,
    pub inset_bottom: Length,
    pub elevation: Option<Elevation>,
    pub material: Option<LiquidGlass>,
    pub opacity: f32,
    pub selected: bool,
    pub clip: bool,
    pub disabled: bool,
    pub cursor: Option<CursorStyle>,
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            min_height: Length::Auto,
            max_width: Length::Auto,
            max_height: Length::Auto,
            padding: Edges::all(0.),
            margin: Edges::all(Length::Px(0.)),
            box_sizing: BoxSizing::BorderBox,
            aspect_ratio: None,
            gap: 0.,
            grow: 0.,
            shrink: 1.,
            wrap: false,
            direction: plico::Direction::Ltr,
            align: None,
            justify: None,
            background: None,
            hover_background: None,
            pressed_background: None,
            border_width: 0.,
            border_color: None,
            radius: 0.,
            corner_smoothing: 1.0,
            position: Position::Relative,
            inset_left: Length::Auto,
            inset_right: Length::Auto,
            inset_top: Length::Auto,
            inset_bottom: Length::Auto,
            elevation: None,
            material: None,
            opacity: 1.0,
            selected: false,
            clip: false,
            disabled: false,
            cursor: None,
        }
    }
}

impl BoxStyle {
    /// Apply a controlled style and return its default layout and paint invalidation.
    #[inline]
    pub(crate) fn update(&mut self, next: Self) -> crate::DirtyFlags {
        use crate::DirtyFlags;
        if *self == next {
            DirtyFlags::empty()
        } else {
            *self = next;
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        }
    }

    /// Resolve one layout axis against available space and an intrinsic fallback.
    #[inline]
    pub fn resolve_axis(len: Length, available: f32, fallback: f32) -> f32 {
        match len {
            Length::Px(v) => v,
            Length::Percent(p) if available.is_finite() => available * (p / 100.),
            _ => fallback,
        }
    }

    /// Resolve width and height from `self` against `constraints` and fallback sizes.
    #[inline]
    pub fn resolve_size(
        &self,
        constraints: crate::widget::BoxConstraints,
        fallback_w: f32,
        fallback_h: f32,
    ) -> crate::widget::Size {
        let w = Self::resolve_axis(self.width, constraints.max.width, fallback_w);
        let h = Self::resolve_axis(self.height, constraints.max.height, fallback_h);
        constraints.constrain(crate::widget::Size::new(w, h))
    }

    // Keep in sync with the percentage-bearing fields in to_taffy_flex.
    pub(crate) fn uses_parent_size(&self) -> bool {
        [
            self.width,
            self.height,
            self.min_width,
            self.min_height,
            self.max_width,
            self.max_height,
            self.margin.left,
            self.margin.right,
            self.margin.top,
            self.margin.bottom,
            self.inset_left,
            self.inset_top,
            self.inset_right,
            self.inset_bottom,
        ]
        .iter()
        .any(|len| matches!(len, Length::Percent(_)))
    }

    /// Convert to a `taffy::Style` for Flex/Block layout containers.
    pub fn to_taffy_flex(&self, direction: FlexDirection) -> taffy::Style {
        let to_dim = |l: Length| match l {
            Length::Auto => taffy::Dimension::auto(),
            Length::Px(v) => taffy::Dimension::length(v),
            Length::Percent(v) => taffy::Dimension::percent(v / 100.0),
        };
        let to_lpa_len = |l: Length| match l {
            Length::Auto => taffy::LengthPercentageAuto::auto(),
            Length::Px(v) => taffy::LengthPercentageAuto::length(v),
            Length::Percent(v) => taffy::LengthPercentageAuto::percent(v / 100.0),
        };
        let to_lp = |v: f32| taffy::LengthPercentage::length(v);

        taffy::Style {
            display: taffy::Display::Flex,
            box_sizing: match self.box_sizing {
                BoxSizing::BorderBox => taffy::BoxSizing::BorderBox,
                BoxSizing::ContentBox => taffy::BoxSizing::ContentBox,
            },
            aspect_ratio: self.aspect_ratio,
            direction: match self.direction {
                plico::Direction::Ltr => taffy::Direction::Ltr,
                plico::Direction::Rtl => taffy::Direction::Rtl,
            },
            position: match self.position {
                Position::Static | Position::Relative => taffy::Position::Relative,
                Position::Absolute => taffy::Position::Absolute,
            },
            inset: taffy::Rect {
                left: to_lpa_len(self.inset_left),
                top: to_lpa_len(self.inset_top),
                right: to_lpa_len(self.inset_right),
                bottom: to_lpa_len(self.inset_bottom),
            },
            flex_direction: match direction {
                FlexDirection::Column => taffy::FlexDirection::Column,
                FlexDirection::Row => taffy::FlexDirection::Row,
                FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
                FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
            },
            flex_wrap: if self.wrap {
                taffy::FlexWrap::Wrap
            } else {
                taffy::FlexWrap::NoWrap
            },
            flex_grow: self.grow,
            flex_shrink: self.shrink,
            align_items: self
                .align
                .map(plico::taffy_layout::alignment)
                .unwrap_or_default(),
            justify_content: self
                .justify
                .map(plico::taffy_layout::justification)
                .unwrap_or_default(),
            size: taffy::Size {
                width: to_dim(self.width),
                height: to_dim(self.height),
            },
            min_size: taffy::Size {
                width: to_lpa_len(self.min_width),
                height: to_lpa_len(self.min_height),
            },
            max_size: taffy::Size {
                width: to_lpa_len(self.max_width),
                height: to_lpa_len(self.max_height),
            },
            padding: taffy::Rect {
                top: to_lp(self.padding.top),
                right: to_lp(self.padding.right),
                bottom: to_lp(self.padding.bottom),
                left: to_lp(self.padding.left),
            },
            margin: taffy::Rect {
                top: to_lpa_len(self.margin.top),
                right: to_lpa_len(self.margin.right),
                bottom: to_lpa_len(self.margin.bottom),
                left: to_lpa_len(self.margin.left),
            },
            border: taffy::Rect {
                top: to_lp(self.border_width),
                right: to_lp(self.border_width),
                bottom: to_lp(self.border_width),
                left: to_lp(self.border_width),
            },
            gap: taffy::Size {
                width: to_lp(self.gap),
                height: to_lp(self.gap),
            },
            ..taffy::Style::DEFAULT
        }
    }
}

/// Shared builder style methods implemented on any builder holding a `BoxStyle` field.
#[macro_export]
macro_rules! impl_box_style_methods {
    ($field:ident) => {
        pub fn width(mut self, value: impl Into<$crate::Length>) -> Self {
            self.$field.width = value.into();
            self
        }

        pub fn height(mut self, value: impl Into<$crate::Length>) -> Self {
            self.$field.height = value.into();
            self
        }

        pub fn width_percent(mut self, value: f32) -> Self {
            self.$field.width = $crate::Length::Percent(value);
            self
        }

        pub fn height_percent(mut self, value: f32) -> Self {
            self.$field.height = $crate::Length::Percent(value);
            self
        }

        /// Semantic helper: `width: 100%`.
        pub fn width_full(mut self) -> Self {
            self.$field.width = $crate::Length::Percent(100.);
            self
        }

        /// Semantic helper: `height: 100%`.
        pub fn height_full(mut self) -> Self {
            self.$field.height = $crate::Length::Percent(100.);
            self
        }

        /// Semantic helper: `width: 100%` and `height: 100%`.
        pub fn size_full(mut self) -> Self {
            self.$field.width = $crate::Length::Percent(100.);
            self.$field.height = $crate::Length::Percent(100.);
            self
        }

        pub fn size(
            mut self,
            width: impl Into<$crate::Length>,
            height: impl Into<$crate::Length>,
        ) -> Self {
            self.$field.width = width.into();
            self.$field.height = height.into();
            self
        }

        pub fn min_width(mut self, value: impl Into<$crate::Length>) -> Self {
            self.$field.min_width = value.into();
            self
        }

        pub fn min_height(mut self, value: impl Into<$crate::Length>) -> Self {
            self.$field.min_height = value.into();
            self
        }

        pub fn max_width(mut self, value: impl Into<$crate::Length>) -> Self {
            self.$field.max_width = value.into();
            self
        }

        pub fn max_height(mut self, value: impl Into<$crate::Length>) -> Self {
            self.$field.max_height = value.into();
            self
        }

        pub fn box_sizing(mut self, sizing: plico::BoxSizing) -> Self {
            self.$field.box_sizing = sizing;
            self
        }

        pub fn aspect_ratio(mut self, ratio: f32) -> Self {
            self.$field.aspect_ratio = (ratio.is_finite() && ratio > 0.).then_some(ratio);
            self
        }

        pub fn padding_edges(mut self, padding: $crate::Edges<f32>) -> Self {
            self.$field.padding = padding;
            self
        }

        pub fn padding(mut self, value: f32) -> Self {
            self.$field.padding = $crate::Edges::all(value);
            self
        }

        pub fn padding_x(mut self, value: f32) -> Self {
            self.$field.padding.left = value;
            self.$field.padding.right = value;
            self
        }

        pub fn padding_y(mut self, value: f32) -> Self {
            self.$field.padding.top = value;
            self.$field.padding.bottom = value;
            self
        }

        pub fn padding_top(mut self, value: f32) -> Self {
            self.$field.padding.top = value;
            self
        }

        pub fn padding_bottom(mut self, value: f32) -> Self {
            self.$field.padding.bottom = value;
            self
        }

        pub fn padding_left(mut self, value: f32) -> Self {
            self.$field.padding.left = value;
            self
        }

        pub fn padding_right(mut self, value: f32) -> Self {
            self.$field.padding.right = value;
            self
        }

        pub fn margin(mut self, value: impl Into<$crate::Length>) -> Self {
            let value = value.into();
            self.$field.margin = $crate::Edges::all(value);
            self
        }

        pub fn margin_x(mut self, value: impl Into<$crate::Length>) -> Self {
            let value = value.into();
            self.$field.margin.left = value;
            self.$field.margin.right = value;
            self
        }

        pub fn margin_y(mut self, value: impl Into<$crate::Length>) -> Self {
            let value = value.into();
            self.$field.margin.top = value;
            self.$field.margin.bottom = value;
            self
        }

        pub fn margin_left(mut self, value: impl Into<$crate::Length>) -> Self {
            let value = value.into();
            self.$field.margin.left = value;
            self
        }

        pub fn margin_right(mut self, value: impl Into<$crate::Length>) -> Self {
            self.$field.margin.right = value.into();
            self
        }

        pub fn margin_top(mut self, value: impl Into<$crate::Length>) -> Self {
            let value = value.into();
            self.$field.margin.top = value;
            self
        }

        pub fn margin_bottom(mut self, value: impl Into<$crate::Length>) -> Self {
            let value = value.into();
            self.$field.margin.bottom = value;
            self
        }

        pub fn gap(mut self, value: f32) -> Self {
            self.$field.gap = value;
            self
        }

        pub fn grow(mut self, value: f32) -> Self {
            self.$field.grow = value;
            self
        }

        pub fn shrink(mut self, value: f32) -> Self {
            self.$field.shrink = value;
            self
        }

        pub fn wrap(mut self, value: bool) -> Self {
            self.$field.wrap = value;
            self
        }

        pub fn align(mut self, value: $crate::Align) -> Self {
            self.$field.align = Some(value);
            self
        }

        pub fn justify(mut self, value: $crate::Justify) -> Self {
            self.$field.justify = Some(value);
            self
        }

        /// Semantic helper: center both axes.
        pub fn center(mut self) -> Self {
            self.$field.align = Some($crate::Align::Center);
            self.$field.justify = Some($crate::Justify::Center);
            self
        }

        pub fn background(mut self, color: $crate::Color) -> Self {
            self.$field.background = Some(color);
            self
        }

        pub fn hover_background(mut self, color: $crate::Color) -> Self {
            self.$field.hover_background = Some(color);
            self
        }

        pub fn pressed_background(mut self, color: $crate::Color) -> Self {
            self.$field.pressed_background = Some(color);
            self
        }

        pub fn border(mut self, width: f32, color: $crate::Color) -> Self {
            self.$field.border_width = width;
            self.$field.border_color = Some(color);
            self
        }

        pub fn radius(mut self, value: f32) -> Self {
            self.$field.radius = value;
            self
        }

        pub fn corner_smoothing(mut self, value: f32) -> Self {
            self.$field.corner_smoothing = value.clamp(0., 1.);
            self
        }

        /// Set the inline layout direction.
        pub fn direction(mut self, direction: plico::Direction) -> Self {
            self.$field.direction = direction;
            self
        }

        pub fn position(mut self, value: $crate::Position) -> Self {
            self.$field.position = value;
            self
        }

        pub fn absolute(
            mut self,
            x: impl Into<$crate::Length>,
            y: impl Into<$crate::Length>,
        ) -> Self {
            self.$field.position = $crate::Position::Absolute;
            self.$field.inset_left = x.into();
            self.$field.inset_right = $crate::Length::Auto;
            self.$field.inset_top = y.into();
            self.$field.inset_bottom = $crate::Length::Auto;
            self
        }

        /// Position an overlay relative to the right and top edges of its parent.
        pub fn absolute_right(
            mut self,
            right: impl Into<$crate::Length>,
            top: impl Into<$crate::Length>,
        ) -> Self {
            self.$field.position = $crate::Position::Absolute;
            self.$field.inset_left = $crate::Length::Auto;
            self.$field.inset_right = right.into();
            self.$field.inset_top = top.into();
            self.$field.inset_bottom = $crate::Length::Auto;
            self
        }

        /// Position an overlay relative to the right and bottom edges.
        pub fn absolute_bottom_right(
            mut self,
            right: impl Into<$crate::Length>,
            bottom: impl Into<$crate::Length>,
        ) -> Self {
            self.$field.position = $crate::Position::Absolute;
            self.$field.inset_left = $crate::Length::Auto;
            self.$field.inset_right = right.into();
            self.$field.inset_top = $crate::Length::Auto;
            self.$field.inset_bottom = bottom.into();
            self
        }

        pub fn elevation(mut self, value: $crate::Elevation) -> Self {
            self.$field.elevation = Some(value);
            self
        }

        pub fn material(mut self, value: $crate::LiquidGlass) -> Self {
            self.$field.material = Some(value);
            self
        }

        pub fn opacity(mut self, value: f32) -> Self {
            self.$field.opacity = value.clamp(0., 1.);
            self
        }

        pub fn selected(mut self, value: bool) -> Self {
            self.$field.selected = value;
            self
        }

        pub fn clip(mut self, value: bool) -> Self {
            self.$field.clip = value;
            self
        }

        pub fn disabled(mut self, value: bool) -> Self {
            self.$field.disabled = value;
            self
        }
    };
}
