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
            let previous = std::mem::replace(self, next);
            let mut dirty = DirtyFlags::PAINT;
            if previous.disabled != next.disabled || previous.selected != next.selected {
                dirty |= DirtyFlags::ACCESS;
            }
            if previous.opacity != next.opacity {
                dirty |= DirtyFlags::PLACEMENT;
            }
            // Keep clipping geometry and embedded-view coverage conservative.
            let visual = Self {
                background: next.background,
                hover_background: next.hover_background,
                pressed_background: next.pressed_background,
                border_color: next.border_color,
                opacity: next.opacity,
                cursor: next.cursor,
                disabled: next.disabled,
                selected: next.selected,
                radius: if previous.clip {
                    previous.radius
                } else {
                    next.radius
                },
                corner_smoothing: if previous.clip {
                    previous.corner_smoothing
                } else {
                    next.corner_smoothing
                },
                ..previous
            };
            if previous.background.is_some() != next.background.is_some() || visual != next {
                dirty |= DirtyFlags::LAYOUT;
            }
            dirty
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

#[doc(hidden)]
pub use plico::builder_setters;

/// Shared builder style methods implemented on any builder holding a `BoxStyle` field.
#[macro_export]
macro_rules! impl_box_style_methods {
    (@setters $($methods:tt)*) => {
        $crate::style::builder_setters! { $($methods)* }
    };

    ($field:ident $(, $program:ident)?) => {
        $crate::impl_box_style_methods! { @setters
            width(value: impl Into<$crate::Length>) => $field.width = value.into();
            height(value: impl Into<$crate::Length>) => $field.height = value.into();
            width_percent(value: f32) => $field.width = $crate::Length::Percent(value);
            height_percent(value: f32) => $field.height = $crate::Length::Percent(value);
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

        $crate::impl_box_style_methods! { @setters
            min_width(value: impl Into<$crate::Length>) => $field.min_width = value.into();
            min_height(value: impl Into<$crate::Length>) => $field.min_height = value.into();
            max_width(value: impl Into<$crate::Length>) => $field.max_width = value.into();
            max_height(value: impl Into<$crate::Length>) => $field.max_height = value.into();
            box_sizing(sizing: plico::BoxSizing) => $field.box_sizing = sizing;
            aspect_ratio(ratio: f32) =>
                $field.aspect_ratio = (ratio.is_finite() && ratio > 0.).then_some(ratio);
            padding_edges(padding: $crate::Edges<f32>) => $field.padding = padding;
            padding(value: f32) => $field.padding = $crate::Edges::all(value);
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

        $crate::impl_box_style_methods! { @setters
            padding_top(value: f32) => $field.padding.top = value;
            padding_bottom(value: f32) => $field.padding.bottom = value;
            padding_left(value: f32) => $field.padding.left = value;
            padding_right(value: f32) => $field.padding.right = value;
            margin(value: impl Into<$crate::Length>) =>
                $field.margin = $crate::Edges::all(value.into());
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

        $crate::impl_box_style_methods! { @setters
            margin_left(value: impl Into<$crate::Length>) => $field.margin.left = value.into();
            margin_right(value: impl Into<$crate::Length>) => $field.margin.right = value.into();
            margin_top(value: impl Into<$crate::Length>) => $field.margin.top = value.into();
            margin_bottom(value: impl Into<$crate::Length>) => $field.margin.bottom = value.into();
            gap(value: f32) => $field.gap = value;
            grow(value: f32) => $field.grow = value;
            shrink(value: f32) => $field.shrink = value;
            wrap(value: bool) => $field.wrap = value;
            align(value: $crate::Align) => $field.align = Some(value);
            justify(value: $crate::Justify) => $field.justify = Some(value);
        }

        /// A horizontal capsule. The width still comes from content or layout.
        pub fn capsule(self, height: f32) -> Self {
            self.height(height).radius(height * 0.5).corner_smoothing(0.)
        }

        /// A fixed, non-shrinking circle, including inside flex rows.
        pub fn circle(self, diameter: f32) -> Self {
            self.capsule(diameter).width(diameter).shrink(0.)
        }

        /// Semantic helper: center both axes.
        pub fn center(mut self) -> Self {
            self.$field.align = Some($crate::Align::Center);
            self.$field.justify = Some($crate::Justify::Center);
            self
        }

        $crate::impl_box_style_methods! { @setters
            background(color: $crate::Color) => $field.background = Some(color);
            hover_background(color: $crate::Color) => $field.hover_background = Some(color);
            pressed_background(color: $crate::Color) => $field.pressed_background = Some(color);
        }

        pub fn border(mut self, width: f32, color: $crate::Color) -> Self {
            self.$field.border_width = width;
            self.$field.border_color = Some(color);
            self
        }

        $crate::impl_box_style_methods! { @setters
            radius(value: f32) => $field.radius = value;
            corner_smoothing(value: f32) => $field.corner_smoothing = value.clamp(0., 1.);
            /// Set the inline layout direction.
            direction(direction: plico::Direction) => $field.direction = direction;
            position(value: $crate::Position) => $field.position = value;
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

        pub fn material(mut self, value: $crate::LiquidGlass) -> Self {
            self.$field.material = Some(value);
            $(self.$program = value.enabled.then($crate::widgets::panel_glass::GlassProgram::bind);)?
            self
        }

        $(
            /// Apply a material already bound by a parent or composite control.
            pub fn bound_material(mut self, glass: $crate::widgets::BoundGlass) -> Self {
                self.$field.material = Some(glass.value());
                self.$program = glass.enabled_program();
                self
            }
        )?

        $crate::impl_box_style_methods! { @setters
            elevation(value: $crate::Elevation) => $field.elevation = Some(value);
            opacity(value: f32) => $field.opacity = value.clamp(0., 1.);
            selected(value: bool) => $field.selected = value;
            clip(value: bool) => $field.clip = value;
            disabled(value: bool) => $field.disabled = value;
        }
    };
}
