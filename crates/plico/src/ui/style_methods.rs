//! Style setters shared by layout nodes and leaf builders.

macro_rules! style_methods {
    ($($field:ident).+) => {
        pub fn elevation(mut self, elevation: crate::Elevation) -> Self {
            elevation.apply(&mut self.$($field).+);
            self
        }

        crate::ui::style_methods::style_methods!(@methods [mut self] [Self] [self] $(.$field)+);
    };
    (@borrowed) => {
        pub fn elevation(&mut self, elevation: crate::Elevation) -> &mut Self {
            elevation.apply(self);
            self
        }

        crate::ui::style_methods::style_methods!(@methods [&mut self] [&mut Self] [self]);
    };
    (@methods [$($receiver:tt)+] [$($ret:tt)+] [$this:ident] $(.$field:ident)*) => {
        pub fn min_height($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_dimension("min_height", value.into());
            $this
        }

        pub fn display($($receiver)+, value: crate::Display) -> $($ret)+ {
            $this$(.$field)*.layout.display = value;
            $this
        }

        pub fn flex_direction($($receiver)+, value: crate::FlexDirection) -> $($ret)+ {
            $this$(.$field)*.layout.flex_direction = Some(value);
            $this
        }

        pub fn flex_wrap($($receiver)+, value: crate::FlexWrap) -> $($ret)+ {
            $this$(.$field)*.layout.flex_wrap = Some(value);
            $this
        }

        pub fn box_sizing($($receiver)+, value: crate::BoxSizing) -> $($ret)+ {
            $this$(.$field)*.layout.box_sizing = value;
            $this
        }

        pub fn direction($($receiver)+, value: crate::Direction) -> $($ret)+ {
            $this$(.$field)*.layout.direction = value;
            $this
        }

        pub fn position($($receiver)+, value: crate::Position) -> $($ret)+ {
            $this$(.$field)*.layout.position = value;
            $this
        }

        pub fn grid_flow($($receiver)+, value: crate::GridFlow) -> $($ret)+ {
            $this$(.$field)*.layout.grid_flow = value;
            $this
        }

        pub fn align_self($($receiver)+, value: crate::Align) -> $($ret)+ {
            $this$(.$field)*.layout.align_self = Some(value);
            $this
        }

        pub fn justify_self($($receiver)+, value: crate::Align) -> $($ret)+ {
            $this$(.$field)*.layout.justify_self = Some(value);
            $this
        }

        pub fn justify_items($($receiver)+, value: crate::Align) -> $($ret)+ {
            $this$(.$field)*.layout.justify_items = Some(value);
            $this
        }

        pub fn align_content($($receiver)+, value: crate::Justify) -> $($ret)+ {
            $this$(.$field)*.layout.align_content = Some(value);
            $this
        }

        pub fn aspect_ratio($($receiver)+, value: f32) -> $($ret)+ {
            $this$(.$field)*.layout.aspect_ratio = Some(value);
            $this
        }

        pub fn flex_basis($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.layout.flex_basis = value.into();
            $this
        }

        pub fn flex_line_count($($receiver)+, value: u16) -> $($ret)+ {
            $this$(.$field)*.layout.flex_line_count = value;
            $this
        }

        pub fn column_gap($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.layout.gap[0] = Some(value.into());
            $this
        }

        pub fn row_gap($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.layout.gap[1] = Some(value.into());
            $this
        }

        pub fn margin($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*
                .set_edges("margin", crate::Edges::all(value.into()));
            $this
        }

        pub fn margin_edges($($receiver)+, value: crate::Edges<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edges("margin", value);
            $this
        }

        pub fn margin_left($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("margin", "left", value.into());
            $this
        }

        pub fn margin_right($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("margin", "right", value.into());
            $this
        }

        pub fn margin_top($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("margin", "top", value.into());
            $this
        }

        pub fn margin_bottom($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("margin", "bottom", value.into());
            $this
        }

        pub fn padding_edges($($receiver)+, value: crate::Edges<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edges("padding", value);
            $this
        }

        pub fn padding_left($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("padding", "left", value.into());
            $this
        }

        pub fn padding_right($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("padding", "right", value.into());
            $this
        }

        pub fn padding_top($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("padding", "top", value.into());
            $this
        }

        pub fn padding_bottom($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("padding", "bottom", value.into());
            $this
        }

        pub fn inset($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*
                .set_edges("inset", crate::Edges::all(value.into()));
            $this
        }

        pub fn inset_edges($($receiver)+, value: crate::Edges<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edges("inset", value);
            $this
        }

        pub fn inset_left($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("inset", "left", value.into());
            $this
        }

        pub fn inset_right($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("inset", "right", value.into());
            $this
        }

        pub fn inset_top($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("inset", "top", value.into());
            $this
        }

        pub fn inset_bottom($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_edge("inset", "bottom", value.into());
            $this
        }

        pub fn grid_row($($receiver)+, start: crate::GridLine, end: crate::GridLine) -> $($ret)+ {
            $this$(.$field)*.layout.grid_row = [start, end];
            $this
        }

        pub fn grid_column($($receiver)+, start: crate::GridLine, end: crate::GridLine) -> $($ret)+ {
            $this$(.$field)*.layout.grid_column = [start, end];
            $this
        }

        /// Move the rendered subtree relative to its layout position. Fractional
        /// offsets retain the resting text raster phase. Use layout positioning
        /// when the offset should define a new resting position.
        pub fn translate($($receiver)+, x: f32, y: f32) -> $($ret)+ {
            $this$(.$field)*.translate = [x, y];
            $this
        }

        pub fn scale($($receiver)+, x: f32, y: f32) -> $($ret)+ {
            $this$(.$field)*.scale = [x, y];
            $this
        }

        pub fn padding($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_spacing("padding", value.into());
            $this
        }

        pub fn padding_x($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_spacing("padding_x", value.into());
            $this
        }

        pub fn padding_y($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_spacing("padding_y", value.into());
            $this
        }

        pub fn border($($receiver)+, width: f32, color: crate::Color) -> $($ret)+ {
            $this$(.$field)*.set_border(width, color);
            $this
        }

        pub fn width($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_dimension("width", value.into());
            $this
        }

        pub fn height($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_dimension("height", value.into());
            $this
        }

        pub fn width_percent($($receiver)+, value: f32) -> $($ret)+ {
            $this$(.$field)*
                .set_dimension("width", crate::Length::Percent(value));
            $this
        }

        pub fn height_percent($($receiver)+, value: f32) -> $($ret)+ {
            $this$(.$field)*
                .set_dimension("height", crate::Length::Percent(value));
            $this
        }

        pub fn min_width($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_dimension("min_width", value.into());
            $this
        }

        pub fn max_height($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_dimension("max_height", value.into());
            $this
        }

        pub fn max_width($($receiver)+, value: impl Into<crate::Length>) -> $($ret)+ {
            $this$(.$field)*.set_dimension("max_width", value.into());
            $this
        }

        pub fn grow($($receiver)+, value: f32) -> $($ret)+ {
            $this$(.$field)*.grow = value;
            $this
        }

        pub fn clip($($receiver)+, value: bool) -> $($ret)+ {
            $this$(.$field)*.clip = value;
            $this
        }

        /// An outer box shadow, excluded from the node interior.
        pub fn shadow($($receiver)+, shadow: crate::BoxShadow) -> $($ret)+ {
            $this$(.$field)*.shadow = Some(shadow);
            $this
        }

        /// Add a broad ambient shadow beneath the primary contact shadow.
        pub fn ambient_shadow($($receiver)+, shadow: crate::BoxShadow) -> $($ret)+ {
            $this$(.$field)*.ambient_shadow = Some(shadow);
            $this
        }

        /// Add an inner shadow clipped to the node contour.
        pub fn inset_shadow($($receiver)+, shadow: crate::BoxShadow) -> $($ret)+ {
            $this$(.$field)*.inset_shadow = Some(shadow);
            $this
        }

        /// Clear contact, ambient and inset shadows.
        pub fn no_shadow($($receiver)+) -> $($ret)+ {
            $this$(.$field)*.shadow = None;
            $this$(.$field)*.ambient_shadow = None;
            $this$(.$field)*.inset_shadow = None;
            $this
        }

        /// Blur this node and its content, in logical Gaussian sigma units.
        pub fn blur($($receiver)+, sigma: f32) -> $($ret)+ {
            $this$(.$field)*.foreground_blur = sigma;
            $this
        }

        /// Tint only the background; text and child controls remain opaque.
        pub fn background_alpha($($receiver)+, alpha: f32) -> $($ret)+ {
            $this$(.$field)*.background_alpha = alpha;
            $this
        }

        /// Override the platform cursor for this node without making it clickable.
        pub fn cursor($($receiver)+, cursor: crate::CursorStyle) -> $($ret)+ {
            $this$(.$field)*.cursor = Some(cursor);
            $this
        }

        pub fn corner_smoothing($($receiver)+, value: f32) -> $($ret)+ {
            $this$(.$field)*.corner_smoothing = value;
            $this
        }

        pub fn radius($($receiver)+, px: f32) -> $($ret)+ {
            $this$(.$field)*.radius = px;
            $this$(.$field)*.corner_radii = None;
            $this
        }

        /// Mount at this presentation, then animate to the authored target using
        /// the host's motion clock. Descendants share the group's transform.
        pub fn enter_from($($receiver)+, presentation: crate::Presentation) -> $($ret)+ {
            $this$(.$field)*.enter_from = Some(presentation);
            $this
        }

        pub fn transition($($receiver)+, milliseconds: u16) -> $($ret)+ {
            $this$(.$field)*.transition_ms = milliseconds;
            $this
        }

        pub fn background($($receiver)+, color: crate::Color) -> $($ret)+ {
            $this$(.$field)*.background = Some(color);
            $this
        }
    };
}

pub(super) use style_methods;

impl crate::Style {
    style_methods!(@borrowed);
    crate::macro_support::text_style_methods!(borrowed());

    /// Start with the framework's neutral style defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Build a reusable style value before borrowing a UI context.
    pub fn apply(mut self, edit: impl FnOnce(&mut Self)) -> Self {
        edit(&mut self);
        self
    }
}
