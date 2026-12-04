//! Style setters shared by layout nodes and leaf builders.

macro_rules! style_methods {
    ($($field:ident).+) => {
        pub fn elevation(mut self, elevation: crate::Elevation) -> Self {
            elevation.apply(&mut self.$($field).+);
            self
        }

        pub fn min_height(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_dimension("min_height", value.into());
            self
        }

        pub fn display(mut self, value: crate::Display) -> Self {
            self.$($field).+.layout.display = value;
            self
        }

        pub fn flex_direction(mut self, value: crate::FlexDirection) -> Self {
            self.$($field).+.layout.flex_direction = Some(value);
            self
        }

        pub fn flex_wrap(mut self, value: crate::FlexWrap) -> Self {
            self.$($field).+.layout.flex_wrap = Some(value);
            self
        }

        pub fn box_sizing(mut self, value: crate::BoxSizing) -> Self {
            self.$($field).+.layout.box_sizing = value;
            self
        }

        pub fn direction(mut self, value: crate::Direction) -> Self {
            self.$($field).+.layout.direction = value;
            self
        }

        pub fn position(mut self, value: crate::Position) -> Self {
            self.$($field).+.layout.position = value;
            self
        }

        pub fn grid_flow(mut self, value: crate::GridFlow) -> Self {
            self.$($field).+.layout.grid_flow = value;
            self
        }

        pub fn align_self(mut self, value: crate::Align) -> Self {
            self.$($field).+.layout.align_self = Some(value);
            self
        }

        pub fn justify_self(mut self, value: crate::Align) -> Self {
            self.$($field).+.layout.justify_self = Some(value);
            self
        }

        pub fn justify_items(mut self, value: crate::Align) -> Self {
            self.$($field).+.layout.justify_items = Some(value);
            self
        }

        pub fn align_content(mut self, value: crate::Justify) -> Self {
            self.$($field).+.layout.align_content = Some(value);
            self
        }

        pub fn aspect_ratio(mut self, value: f32) -> Self {
            self.$($field).+.layout.aspect_ratio = Some(value);
            self
        }

        pub fn flex_basis(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.layout.flex_basis = value.into();
            self
        }

        pub fn flex_line_count(mut self, value: u16) -> Self {
            self.$($field).+.layout.flex_line_count = value;
            self
        }

        pub fn column_gap(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.layout.gap[0] = Some(value.into());
            self
        }

        pub fn row_gap(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.layout.gap[1] = Some(value.into());
            self
        }

        pub fn margin(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+
                .set_edges("margin", crate::Edges::all(value.into()));
            self
        }

        pub fn margin_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
            self.$($field).+.set_edges("margin", value);
            self
        }

        pub fn margin_left(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("margin", "left", value.into());
            self
        }

        pub fn margin_right(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("margin", "right", value.into());
            self
        }

        pub fn margin_top(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("margin", "top", value.into());
            self
        }

        pub fn margin_bottom(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("margin", "bottom", value.into());
            self
        }

        pub fn padding_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
            self.$($field).+.set_edges("padding", value);
            self
        }

        pub fn padding_left(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("padding", "left", value.into());
            self
        }

        pub fn padding_right(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("padding", "right", value.into());
            self
        }

        pub fn padding_top(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("padding", "top", value.into());
            self
        }

        pub fn padding_bottom(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("padding", "bottom", value.into());
            self
        }

        pub fn inset(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+
                .set_edges("inset", crate::Edges::all(value.into()));
            self
        }

        pub fn inset_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
            self.$($field).+.set_edges("inset", value);
            self
        }

        pub fn inset_left(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("inset", "left", value.into());
            self
        }

        pub fn inset_right(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("inset", "right", value.into());
            self
        }

        pub fn inset_top(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("inset", "top", value.into());
            self
        }

        pub fn inset_bottom(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_edge("inset", "bottom", value.into());
            self
        }

        pub fn grid_row(mut self, start: crate::GridLine, end: crate::GridLine) -> Self {
            self.$($field).+.layout.grid_row = [start, end];
            self
        }

        pub fn grid_column(mut self, start: crate::GridLine, end: crate::GridLine) -> Self {
            self.$($field).+.layout.grid_column = [start, end];
            self
        }

        /// Move the rendered subtree relative to its layout position. Fractional
        /// offsets retain the resting text raster phase. Use layout positioning
        /// when the offset should define a new resting position.
        pub fn translate(mut self, x: f32, y: f32) -> Self {
            self.$($field).+.translate = [x, y];
            self
        }

        pub fn scale(mut self, x: f32, y: f32) -> Self {
            self.$($field).+.scale = [x, y];
            self
        }

        pub fn padding(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_spacing("padding", value.into());
            self
        }

        pub fn padding_x(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_spacing("padding_x", value.into());
            self
        }

        pub fn padding_y(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_spacing("padding_y", value.into());
            self
        }

        pub fn border(mut self, width: f32, color: Color) -> Self {
            self.$($field).+.set_border(width, color);
            self
        }

        pub fn width(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_dimension("width", value.into());
            self
        }

        pub fn height(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_dimension("height", value.into());
            self
        }

        pub fn width_percent(mut self, value: f32) -> Self {
            self.$($field).+
                .set_dimension("width", crate::Length::Percent(value));
            self
        }

        pub fn height_percent(mut self, value: f32) -> Self {
            self.$($field).+
                .set_dimension("height", crate::Length::Percent(value));
            self
        }

        pub fn min_width(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_dimension("min_width", value.into());
            self
        }

        pub fn max_height(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_dimension("max_height", value.into());
            self
        }

        pub fn max_width(mut self, value: impl Into<crate::Length>) -> Self {
            self.$($field).+.set_dimension("max_width", value.into());
            self
        }

        pub fn grow(mut self, value: f32) -> Self {
            self.$($field).+.grow = value;
            self
        }

        pub fn clip(mut self, value: bool) -> Self {
            self.$($field).+.clip = value;
            self
        }

        /// An outer box shadow, excluded from the node interior.
        pub fn shadow(mut self, shadow: crate::BoxShadow) -> Self {
            self.$($field).+.shadow = Some(shadow);
            self
        }

        /// Add a broad ambient shadow beneath the primary contact shadow.
        pub fn ambient_shadow(mut self, shadow: crate::BoxShadow) -> Self {
            self.$($field).+.ambient_shadow = Some(shadow);
            self
        }

        /// Add an inner shadow clipped to the node contour.
        pub fn inset_shadow(mut self, shadow: crate::BoxShadow) -> Self {
            self.$($field).+.inset_shadow = Some(shadow);
            self
        }

        /// Clear contact, ambient and inset shadows.
        pub fn no_shadow(mut self) -> Self {
            self.$($field).+.shadow = None;
            self.$($field).+.ambient_shadow = None;
            self.$($field).+.inset_shadow = None;
            self
        }

        /// Blur this node and its content, in logical Gaussian sigma units.
        pub fn blur(mut self, sigma: f32) -> Self {
            self.$($field).+.foreground_blur = sigma;
            self
        }

        /// Tint only the background; text and child controls remain opaque.
        pub fn background_alpha(mut self, alpha: f32) -> Self {
            self.$($field).+.background_alpha = alpha;
            self
        }

        /// Override the platform cursor for this node without making it clickable.
        pub fn cursor(mut self, cursor: crate::CursorStyle) -> Self {
            self.$($field).+.cursor = Some(cursor);
            self
        }

        pub fn corner_smoothing(mut self, value: f32) -> Self {
            self.$($field).+.corner_smoothing = value;
            self
        }

        pub fn radius(mut self, px: f32) -> Self {
            self.$($field).+.radius = px;
            self.$($field).+.corner_radii = None;
            self
        }

        /// Mount at this presentation, then animate to the authored target using
        /// the host's motion clock. Descendants share the group's transform.
        pub fn enter_from(mut self, presentation: crate::Presentation) -> Self {
            self.$($field).+.enter_from = Some(presentation);
            self
        }

        pub fn transition(mut self, milliseconds: u16) -> Self {
            self.$($field).+.transition_ms = milliseconds;
            self
        }

        pub fn background(mut self, color: Color) -> Self {
            self.$($field).+.background = Some(color);
            self
        }
    };
}

pub(super) use style_methods;
