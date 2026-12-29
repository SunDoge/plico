//! Visual and layout styling values for owned builders.
//!
//! Defaults follow Plico's continuous-corner convention (`corner_smoothing = 1.0`).

pub use plico::{
    AUTO, Align, BoxSizing, Color, CursorStyle, Edges, Elevation, FULL, FrameTime, Justify, Length,
    LiquidGlass, Metrics, Position, Theme, fr, percent, px,
};

/// Overlay roots and state-only scopes take no space in the flow.
pub(crate) fn hidden() -> taffy::Style {
    taffy::Style {
        display: taffy::Display::None,
        ..taffy::Style::DEFAULT
    }
}

/// Taffy's own Size::new is specific to Size<Option<f32>>.
#[inline]
pub(crate) fn taffy_size<T>(width: T, height: T) -> taffy::Size<T> {
    taffy::Size { width, height }
}

/// Box style changes can move elements. They must respect reduced motion
/// even when callers reuse an opacity-only animation.
pub(crate) fn style_animation(animation: plico::Animation) -> plico::Animation {
    animation.validate();
    plico::Animation {
        non_motion: false,
        ..animation
    }
}

pub use plico_renderer::style::resolve_color;

/// Flex direction for container widgets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlexDirection {
    #[default]
    Column,
    ColumnReverse,
    Row,
    RowReverse,
}

// Only temporary builders with theme-dependent defaults need these flags.
// Keep them out of BoxStyle so authored and inherited equal values reconcile
// identically and do not enlarge the retained tree.
#[derive(Default)]
pub(crate) struct ExplicitStyle {
    pub padding: bool,
    pub radius: bool,
    pub gap: bool,
}

impl ExplicitStyle {
    pub fn resolve(&self, style: &mut BoxStyle, radius: f32, padding: Edges<f32>) {
        if !self.radius {
            style.radius = radius;
        }
        if !self.padding {
            style.padding = padding;
        }
    }
}

/// Owned visual & layout style carried by container and control builders.
#[derive(Clone, Copy, Debug, PartialEq, plico::Defaults)]
pub struct BoxStyle {
    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Length,
    pub max_height: Length,
    pub padding: Edges<f32>,
    #[initial(Edges::all(Length::Px(0.)))]
    pub margin: Edges<Length>,
    pub box_sizing: BoxSizing,
    pub aspect_ratio: Option<f32>,
    pub gap: f32,
    pub grow: f32,
    #[initial(1.)]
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
    #[initial(1.0)]
    pub corner_smoothing: f32,
    #[initial(Position::Relative)]
    pub position: Position,
    pub inset_left: Length,
    pub inset_right: Length,
    pub inset_top: Length,
    pub inset_bottom: Length,
    pub elevation: Option<Elevation>,
    pub material: Option<LiquidGlass>,
    #[initial(1.0)]
    pub opacity: f32,
    pub selected: bool,
    pub clip: bool,
    pub disabled: bool,
    pub cursor: Option<CursorStyle>,
}

impl BoxStyle {
    /// Preserve the same radius and smoothing for the surface, border and content mask.
    pub fn contour(&self, rect: kurbo::Rect) -> plico_renderer::BoxContour {
        plico_renderer::BoxContour::new(rect, self.radius).smoothing(self.corner_smoothing)
    }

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
            dirty |= DirtyFlags::PLACEMENT.only_if(previous.opacity != next.opacity);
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
        use taffy::style_helpers::length;
        let to_lpa_len = |l: Length| match l {
            Length::Auto => taffy::LengthPercentageAuto::auto(),
            Length::Px(v) => taffy::LengthPercentageAuto::length(v),
            Length::Percent(v) => taffy::LengthPercentageAuto::percent(v / 100.0),
        };
        let to_dim = |l| taffy::Dimension::from(to_lpa_len(l));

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
            align_items: self.align.map_or_default(plico::taffy_layout::alignment),
            justify_content: self
                .justify
                .map_or_default(plico::taffy_layout::justification),
            size: taffy_size(to_dim(self.width), to_dim(self.height)),
            min_size: taffy_size(to_lpa_len(self.min_width), to_lpa_len(self.min_height)),
            max_size: taffy_size(to_lpa_len(self.max_width), to_lpa_len(self.max_height)),
            padding: taffy::Rect {
                top: length(self.padding.top),
                right: length(self.padding.right),
                bottom: length(self.padding.bottom),
                left: length(self.padding.left),
            },
            margin: taffy::Rect {
                top: to_lpa_len(self.margin.top),
                right: to_lpa_len(self.margin.right),
                bottom: to_lpa_len(self.margin.bottom),
                left: to_lpa_len(self.margin.left),
            },
            border: length(self.border_width),
            gap: length(self.gap),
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

    (@edges $edit:ident, $param:ty, $unit:ty; $($method:ident($($side:ident),+);)*) => {
        $(
            pub fn $method(mut self, value: $param) -> Self {
                let value: $unit = value.into();
                let edges = self.$edit();
                $(edges.$side = value;)+
                self
            }
        )*
    };

    (@square) => {
        /// Set both dimensions to the same number of logical pixels.
        pub fn square(self, side: f32) -> Self {
            self.size(side, side)
        }
    };

    (@bound $field:ident, $program:ident) => {
        /// Apply a material already bound by a parent or composite control.
        pub fn bound_material(mut self, glass: $crate::widgets::BoundGlass) -> Self {
            self.$field.material = Some(glass.value());
            self.$program = glass.enabled_program();
            self
        }
    };
    (@bound $($field:ident)?) => {};

    ($($field:ident)? $(, $program:ident)? $(; $explicit:ident)?) => {
        $crate::impl_box_style_methods! { @setters
            width(value: impl Into<$crate::Length>) => $($field.)?width = value.into();
            height(value: impl Into<$crate::Length>) => $($field.)?height = value.into();
            width_percent(value: f32) => $($field.)?width = $crate::percent(value);
            height_percent(value: f32) => $($field.)?height = $crate::percent(value);
            /// Use the full width of the parent.
            width_full() => $($field.)?width = $crate::FULL;
            /// Use the full height of the parent.
            height_full() => $($field.)?height = $crate::FULL;
        }

        /// Fill both axes of the parent.
        pub fn size_full(self) -> Self {
            self.width_full().height_full()
        }

        pub fn size(self, width: impl Into<$crate::Length>, height: impl Into<$crate::Length>) -> Self {
            self.width(width).height(height)
        }

        $crate::impl_box_style_methods!(@square);

        /// Cover the parent without participating in its flow layout.
        pub fn absolute_fill(self) -> Self {
            self.absolute(0., 0.).size_full()
        }

        /// Share the remaining width of a row, ignoring intrinsic width as a basis.
        pub fn flex_width(self) -> Self {
            self.width(0.).grow(1.)
        }

        /// Share the remaining height of a column, ignoring intrinsic height as a basis.
        pub fn flex_height(self) -> Self {
            self.height(0.).grow(1.)
        }

        $crate::impl_box_style_methods! { @setters
            min_width(value: impl Into<$crate::Length>) => $($field.)?min_width = value.into();
            min_height(value: impl Into<$crate::Length>) => $($field.)?min_height = value.into();
            max_width(value: impl Into<$crate::Length>) => $($field.)?max_width = value.into();
            max_height(value: impl Into<$crate::Length>) => $($field.)?max_height = value.into();
            box_sizing(sizing: plico::BoxSizing) => $($field.)?box_sizing = sizing;
            aspect_ratio(ratio: f32) =>
                $($field.)?aspect_ratio = (ratio.is_finite() && ratio > 0.).then_some(ratio);
        }

        fn edit_padding(&mut self) -> &mut $crate::Edges<f32> {
            $(self.$explicit.padding = true;)?
            &mut self.$($field.)?padding
        }

        /// Concrete edge setter for hosts that bind a typed property.
        pub fn padding_edges(mut self, padding: $crate::Edges<f32>) -> Self {
            *self.edit_padding() = padding;
            self
        }

        /// Uniform inset, `[vertical, horizontal]`, `[top, right, bottom, left]`, or resolved edges.
        pub fn padding(self, value: impl Into<$crate::Edges<f32>>) -> Self {
            self.padding_edges(value.into())
        }

        $crate::impl_box_style_methods! { @edges edit_padding, f32, f32;
            padding_x(left, right);
            padding_y(top, bottom);
            padding_top(top);
            padding_bottom(bottom);
            padding_left(left);
            padding_right(right);
        }

        fn edit_margin(&mut self) -> &mut $crate::Edges<$crate::Length> {
            &mut self.$($field.)?margin
        }

        $crate::impl_box_style_methods! { @edges edit_margin, impl Into<$crate::Length>, $crate::Length;
            margin(top, right, bottom, left);
            margin_x(left, right);
            margin_y(top, bottom);
            margin_top(top);
            margin_bottom(bottom);
            margin_left(left);
            margin_right(right);
        }

        pub fn gap(mut self, value: f32) -> Self {
            $(self.$explicit.gap = true;)?
            self.$($field.)?gap = value;
            self
        }

        $crate::impl_box_style_methods! { @setters
            grow(value: f32) => $($field.)?grow = value;
            shrink(value: f32) => $($field.)?shrink = value;
            wrap(value: bool) => $($field.)?wrap = value;
            align(value: $crate::Align) => $($field.)?align = Some(value);
            justify(value: $crate::Justify) => $($field.)?justify = Some(value);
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
        pub fn center(self) -> Self {
            self.align($crate::Align::Center).justify($crate::Justify::Center)
        }

        $crate::impl_box_style_methods! { @setters
            background(color: $crate::Color) => $($field.)?background = Some(color);
            hover_background(color: $crate::Color) => $($field.)?hover_background = Some(color);
            pressed_background(color: $crate::Color) => $($field.)?pressed_background = Some(color);
        }

        pub fn border(mut self, width: f32, color: $crate::Color) -> Self {
            self.$($field.)?border_width = width;
            self.$($field.)?border_color = Some(color);
            self
        }

        pub fn radius(mut self, value: f32) -> Self {
            $(self.$explicit.radius = true;)?
            self.$($field.)?radius = value;
            self
        }

        $crate::impl_box_style_methods! { @setters
            corner_smoothing(value: f32) => $($field.)?corner_smoothing = value.clamp(0., 1.);
            /// Set the inline layout direction.
            direction(direction: plico::Direction) => $($field.)?direction = direction;
            position(value: $crate::Position) => $($field.)?position = value;
        }

        /// Take the widget out of flow and constrain its sides in CSS edge order.
        pub fn absolute_insets(mut self, insets: $crate::Edges<$crate::Length>) -> Self {
            self.$($field.)?position = $crate::Position::Absolute;
            self.$($field.)?inset_left = insets.left;
            self.$($field.)?inset_right = insets.right;
            self.$($field.)?inset_top = insets.top;
            self.$($field.)?inset_bottom = insets.bottom;
            self
        }

        pub fn absolute(self, x: impl Into<$crate::Length>, y: impl Into<$crate::Length>) -> Self {
            use $crate::Length::Auto;
            self.absolute_insets($crate::Edges::new(y.into(), Auto, Auto, x.into()))
        }

        /// Position an overlay relative to the right and top edges of its parent.
        pub fn absolute_right(self, right: impl Into<$crate::Length>, top: impl Into<$crate::Length>) -> Self {
            use $crate::Length::Auto;
            self.absolute_insets($crate::Edges::new(top.into(), right.into(), Auto, Auto))
        }

        /// Position an overlay relative to the right and bottom edges.
        pub fn absolute_bottom_right(self, right: impl Into<$crate::Length>, bottom: impl Into<$crate::Length>) -> Self {
            use $crate::Length::Auto;
            self.absolute_insets($crate::Edges::new(Auto, right.into(), bottom.into(), Auto))
        }

        pub fn material(mut self, value: $crate::LiquidGlass) -> Self {
            self.$($field.)?material = Some(value);
            $(self.$program = value.enabled.then($crate::widgets::panel_glass::GlassProgram::bind);)?
            self
        }

        $crate::impl_box_style_methods!(@bound $($field)? $(, $program)?);
        $crate::impl_box_style_methods! { @setters
            elevation(value: $crate::Elevation) => $($field.)?elevation = Some(value);
            opacity(value: f32) => $($field.)?opacity = value.clamp(0., 1.);
            selected(value: bool) => $($field.)?selected = value;
            clip(value: bool) => $($field.)?clip = value;
            disabled(value: bool) => $($field.)?disabled = value;
        }
    };
}

// A plain style uses the same setters as a widget, without binding paint resources.
impl BoxStyle {
    crate::impl_box_style_methods!();
}
