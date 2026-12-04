use super::*;

pub(super) struct Leaf<'u, 'e, 't> {
    pub(super) ui: Option<&'u mut UiContext<'e>>,
    pub(super) key: Key,
    pub(super) kind: Kind,
    pub(super) style: Style,
    pub(super) text: Cow<'t, str>,
    pub(super) hovered: bool,
    pub(super) autofocus: bool,
    pub(super) recycle_text: bool,
    pub(super) spans: Vec<crate::TextSpan>,
    pub(super) inline_links: Option<std::sync::Arc<[crate::InlineLink]>>,
    pub(super) material: Option<crate::LiquidGlass>,
}
impl Leaf<'_, '_, '_> {
    fn native_menu(
        &mut self,
        label: &str,
        styled: bool,
        build: impl FnOnce(&mut UiContext<'_>),
        items: impl FnOnce() -> Vec<crate::ContextMenuItem>,
    ) -> Option<crate::ContextMenuSelection> {
        let ui = self.ui.as_ref().expect("one declaration");
        self.style.native_menu_trigger = true;
        self.style.role = Some(crate::WidgetRole::MenuButton);
        self.style.expanded = Some(
            ui.engine
                .anchored_menu_owner
                .and_then(|entity| ui.engine.nodes.get(entity))
                .is_some_and(|node| {
                    node.identity
                        == Identity {
                            parent: ui.parent,
                            key: self.key,
                            scope: ui.scope,
                        }
                }),
        );
        self.children_with_response(label, styled, |cx, response| {
            build(cx);
            if response.clicked() {
                cx.open_button_menu(items());
                if cx.engine.anchored_menu_owner == Some(cx.parent) {
                    let node = cx.engine.nodes.get_mut(cx.parent).unwrap();
                    node.style.expanded = Some(true);
                    node.pending_changes |= Changes::SEMANTICS;
                }
            }
            cx.context_menu_selection()
        })
        .inner
    }

    fn children<R>(
        &mut self,
        name: &str,
        styled: bool,
        build: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> InnerResponse<R> {
        self.children_with_response(name, styled, |cx, _| build(cx))
    }

    fn children_with_response<R>(
        &mut self,
        name: &str,
        styled: bool,
        build: impl FnOnce(&mut UiContext<'_>, Response) -> R,
    ) -> InnerResponse<R> {
        let mut build = Some(build);
        let mut inner = None;
        let response = self.children_with_response_erased(name, styled, &mut |cx, response| {
            inner = Some(build.take().expect("leaf children run once")(cx, response));
        });
        InnerResponse {
            inner: inner.expect("leaf children were built"),
            response,
        }
    }

    // Share button/glass/autofocus setup across closure types and downstream crates.
    #[inline(never)]
    fn children_with_response_erased(
        &mut self,
        name: &str,
        styled: bool,
        build: &mut dyn FnMut(&mut UiContext<'_>, Response),
    ) -> Response {
        let ui = self.ui.take().expect("one declaration");
        let mut style = self.style;
        if styled {
            style.align.get_or_insert(Align::Center);
            style.justify.get_or_insert(Justify::Center);
        }
        style.disabled |= ui.inherited.disabled;
        style.styled_button = styled;
        let mut material = self.material;
        if let Some(ref mut glass) = material {
            style.material_background = true;
            // Disabled controls retain a readable theme surface instead of
            // spending backdrop work on a translucent, noninteractive pane.
            if style.disabled {
                glass.enabled = false;
            }
            if style.background == Some(Color::Accent) {
                // Reflections lighten the glass interior. Use the deeper accent
                // variant underneath to keep the on-accent label readable.
                glass.tint = Color::AccentPressed;
                glass.tint_opacity = 1.;
                glass.fallback = Color::Accent;
            }
            style.background = None;
            style.border_width = 0.;
            if style.layout.position == crate::Position::Static {
                style.layout.position = crate::Position::Relative;
            }
        }
        if styled && style.disabled {
            style.opacity *= 0.45;
        }
        let autofocus = self.autofocus
            && !style.disabled
            && ui
                .engine
                .find_identity(Identity {
                    parent: ui.parent,
                    key: self.key,
                    scope: ui.scope,
                })
                .is_none();
        let entity = ui.engine.declare(
            ui.parent,
            self.key,
            ui.scope,
            Kind::ButtonBase,
            style,
            Cow::Borrowed(""),
        );
        if autofocus {
            ui.engine.autofocus_request = Some(entity);
        }
        ui.engine
            .nodes
            .get_mut(entity)
            .unwrap()
            .set_semantic_label(name);
        let response = Response {
            hovered: !style.disabled && ui.engine.hovered(entity),
            clicked: !style.disabled && ui.engine.clicked(entity),
            enabled: !style.disabled,
            focused: ui.engine.focused() == Some(entity),
        };
        ui.engine.set_grid(entity, None);
        ui.engine.set_spans(entity, &[]);
        ui.with_parent(entity, style, true, |cx| {
            if let Some(mut glass) = material {
                if glass.interactive && !style.disabled {
                    glass.show_interactive(
                        cx,
                        style.radius,
                        style.corner_smoothing,
                        response.hovered,
                        cx.pressed(),
                    );
                } else {
                    if !style.disabled {
                        if cx.pressed() {
                            glass.tint_opacity = (glass.tint_opacity + 0.12).min(1.);
                            glass.rim *= 0.65;
                        } else if response.hovered {
                            glass.tint_opacity = (glass.tint_opacity + 0.06).min(1.);
                            glass.rim = (glass.rim + 0.15).min(1.);
                        }
                    }
                    glass.show(cx, style.radius, style.corner_smoothing);
                }
            }
            build(cx, response);
        });
        response
    }
    fn finish(&mut self) -> (Entity, bool) {
        let ui = self.ui.take().unwrap();
        self.finish_controlled(ui, None)
    }
    fn finish_controlled(
        &mut self,
        ui: &mut UiContext<'_>,
        value: Option<&mut bool>,
    ) -> (Entity, bool) {
        let text = std::mem::take(&mut self.text);
        let mut recycled = None;
        let declared = if self.recycle_text {
            recycled = Some(text.into_owned());
            Cow::Borrowed(recycled.as_ref().unwrap().as_str())
        } else {
            text
        };
        let entity = ui.engine.declare(
            ui.parent, self.key, ui.scope, self.kind, self.style, declared,
        );
        ui.engine.set_spans(entity, &self.spans);
        ui.engine.set_inline_links(entity, self.inline_links.take());
        ui.engine.set_grid(entity, None);
        if let Some(buffer) = recycled {
            ui.engine.format_buffer = buffer;
        }
        self.hovered = !self.style.disabled && ui.engine.hovered(entity);
        let clicked = self.kind.interactive()
            && !self.style.disabled
            && !self.style.checkbox_read_only
            && ui.engine.clicked(entity);
        if clicked && let Some(value) = value {
            *value = !*value;
            self.style.checked = *value;
            let node = ui.engine.nodes.get_mut(entity).unwrap();
            node.style.checked = *value;
            node.style.check_mixed = false;
            node.pending_changes |= Changes::PAINT | Changes::SEMANTICS;
        }
        (entity, clicked)
    }
}
impl Drop for Leaf<'_, '_, '_> {
    fn drop(&mut self) {
        if self.ui.is_some() {
            self.finish();
        }
    }
}
pub struct Text<'u, 'e, 't> {
    pub(super) inner: Leaf<'u, 'e, 't>,
}
impl Text<'_, '_, '_> {
    pub fn spans(mut self, spans: &[crate::TextSpan]) -> Self {
        self.inner.spans.extend_from_slice(spans);
        self
    }
    /// Draw an underline without changing text measurement.
    pub fn underline(mut self, enabled: bool) -> Self {
        self.inner.style.layout.text_underline = enabled;
        self
    }

    /// Identify text that represents the current page in a navigation trail.
    pub fn aria_current_page(mut self) -> Self {
        self.inner.style.layout.current_page = true;
        self
    }

    /// Keep this paragraph on one line and truncate at the width limit.
    pub fn ellipsis(mut self, enabled: bool) -> Self {
        self.inner.style.text_ellipsis = enabled;
        self
    }
    /// Keep text at its intrinsic width and preserve explicit line breaks.
    pub fn no_wrap(mut self) -> Self {
        self.inner.style.text_no_wrap = true;
        self
    }
    /// Add link ranges to this paragraph, which must be in a selectable layout.
    /// Links share the paragraph's shaping, selection and line wrapping.
    pub fn inline_links(mut self, links: std::sync::Arc<[crate::InlineLink]>) -> Self {
        self.inner.style.tab_stop = !links.is_empty();
        self.inner.inline_links = (!links.is_empty()).then_some(links);
        self
    }
    /// Keep a visual text marker out of the surrounding read-only selection.
    pub fn unselectable(mut self) -> Self {
        self.inner.style.selection_excluded = true;
        self
    }

    /// Identify a document heading and its one-based outline level.
    pub fn aria_heading(mut self, level: u8) -> Self {
        self.inner.style.role = Some(crate::WidgetRole::Heading);
        self.inner.style.heading_level = Some(level.max(1));
        self
    }

    /// Align each line within the paragraph's available width.
    pub fn text_align(mut self, align: Align) -> Self {
        self.inner.style.text_align = Some(align);
        self
    }
    pub(crate) fn semantic_role(mut self, role: crate::WidgetRole) -> Self {
        self.inner.style.role = Some(role);
        self
    }
}
pub struct Button<'u, 'e, 't> {
    pub(super) inner: Leaf<'u, 'e, 't>,
    pub(super) icon: Option<crate::SvgAsset>,
    pub(super) accessible_name: Option<Cow<'t, str>>,
    pub(super) primary: bool,
}
macro_rules! common {
    ($name:ident) => {
        impl $name<'_, '_, '_> {
            crate::macro_support::text_style_methods!(owned(inner.style));
            /// Override the theme color for this control's keyboard focus ring.
            pub fn focus_ring_color(mut self, color: Color) -> Self {
                self.inner.style.focus_ring_color = Some(color);
                self
            }
            /// Offset the keyboard focus ring from the control edge in logical pixels.
            /// Negative offsets draw the ring inside clipped containers.
            pub fn focus_ring_offset(mut self, offset: f32) -> Self {
                self.inner.style.focus_ring_offset = offset.is_finite().then_some(offset);
                self
            }
            pub fn min_width(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_dimension("min_width", value.into());
                self
            }
            pub fn max_width(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_dimension("max_width", value.into());
                self
            }
            pub fn max_height(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_dimension("max_height", value.into());
                self
            }
            pub fn height_percent(mut self, value: f32) -> Self {
                self.inner
                    .style
                    .set_dimension("height", crate::Length::Percent(value));
                self
            }
            pub fn display(mut self, value: crate::Display) -> Self {
                self.inner.style.layout.display = value;
                self
            }
            pub fn flex_direction(mut self, value: crate::FlexDirection) -> Self {
                self.inner.style.layout.flex_direction = Some(value);
                self
            }
            pub fn flex_wrap(mut self, value: crate::FlexWrap) -> Self {
                self.inner.style.layout.flex_wrap = Some(value);
                self
            }
            pub fn box_sizing(mut self, value: crate::BoxSizing) -> Self {
                self.inner.style.layout.box_sizing = value;
                self
            }
            pub fn direction(mut self, value: crate::Direction) -> Self {
                self.inner.style.layout.direction = value;
                self
            }
            /// Position this leaf relative to its immediate containing block.
            pub fn absolute(mut self, left: f32, top: f32) -> Self {
                self.inner.style.absolute = Some([left, top]);
                self.inner.style.layout.position = crate::Position::Absolute;
                self
            }
            pub fn position(mut self, value: crate::Position) -> Self {
                self.inner.style.layout.position = value;
                self
            }
            pub fn clip(mut self, value: bool) -> Self {
                self.inner.style.clip = value;
                self
            }
            pub fn grid_flow(mut self, value: crate::GridFlow) -> Self {
                self.inner.style.layout.grid_flow = value;
                self
            }
            pub fn align_self(mut self, value: crate::Align) -> Self {
                self.inner.style.layout.align_self = Some(value);
                self
            }
            pub fn justify_self(mut self, value: crate::Align) -> Self {
                self.inner.style.layout.justify_self = Some(value);
                self
            }
            pub fn justify_items(mut self, value: crate::Align) -> Self {
                self.inner.style.layout.justify_items = Some(value);
                self
            }
            pub fn align_content(mut self, value: crate::Justify) -> Self {
                self.inner.style.layout.align_content = Some(value);
                self
            }
            pub fn aspect_ratio(mut self, value: f32) -> Self {
                self.inner.style.layout.aspect_ratio = Some(value);
                self
            }
            pub fn flex_basis(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.layout.flex_basis = value.into();
                self
            }
            pub fn flex_line_count(mut self, value: u16) -> Self {
                self.inner.style.layout.flex_line_count = value;
                self
            }
            pub fn column_gap(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.layout.gap[0] = Some(value.into());
                self
            }
            pub fn row_gap(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.layout.gap[1] = Some(value.into());
                self
            }
            pub fn margin(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner
                    .style
                    .set_edges("margin", crate::Edges::all(value.into()));
                self
            }
            pub fn margin_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
                self.inner.style.set_edges("margin", value);
                self
            }
            pub fn margin_left(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("margin", "left", value.into());
                self
            }
            pub fn margin_right(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("margin", "right", value.into());
                self
            }
            pub fn margin_top(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("margin", "top", value.into());
                self
            }
            pub fn margin_bottom(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("margin", "bottom", value.into());
                self
            }
            pub fn padding_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
                self.inner.style.set_edges("padding", value);
                self
            }
            pub fn padding_left(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("padding", "left", value.into());
                self
            }
            pub fn padding_right(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("padding", "right", value.into());
                self
            }
            pub fn padding_top(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("padding", "top", value.into());
                self
            }
            pub fn padding_bottom(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("padding", "bottom", value.into());
                self
            }
            pub fn inset(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner
                    .style
                    .set_edges("inset", crate::Edges::all(value.into()));
                self
            }
            pub fn inset_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
                self.inner.style.set_edges("inset", value);
                self
            }
            pub fn inset_left(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("inset", "left", value.into());
                self
            }
            pub fn inset_right(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("inset", "right", value.into());
                self
            }
            pub fn inset_top(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("inset", "top", value.into());
                self
            }
            pub fn inset_bottom(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_edge("inset", "bottom", value.into());
                self
            }
            pub fn grid_row(mut self, start: crate::GridLine, end: crate::GridLine) -> Self {
                self.inner.style.layout.grid_row = [start, end];
                self
            }
            pub fn row_span(self, count: u16) -> Self {
                self.grid_row(crate::GridLine::Auto, crate::GridLine::Span(count))
            }
            pub fn grid_column(mut self, start: crate::GridLine, end: crate::GridLine) -> Self {
                self.inner.style.layout.grid_column = [start, end];
                self
            }
            pub fn column_span(self, count: u16) -> Self {
                self.grid_column(crate::GridLine::Auto, crate::GridLine::Span(count))
            }
            pub fn key(mut self, key: impl Into<Key>) -> Self {
                self.inner.key = key.into();
                self
            }
            pub fn width_percent(mut self, value: f32) -> Self {
                self.inner
                    .style
                    .set_dimension("width", crate::Length::Percent(value));
                self
            }
            pub fn grow(mut self, value: f32) -> Self {
                self.inner.style.grow = value;
                self
            }
            pub fn shrink(mut self, value: f32) -> Self {
                self.inner.style.shrink = value;
                if self.inner.kind == Kind::ButtonBase {
                    self.inner.style.layout.shrink_control = true;
                }
                self
            }
            pub fn padding(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_spacing("padding", value.into());
                self
            }
            pub fn padding_x(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_spacing("padding_x", value.into());
                self
            }
            pub fn padding_y(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_spacing("padding_y", value.into());
                self
            }
            pub fn border(mut self, width: f32, color: Color) -> Self {
                self.inner.style.border_width = width;
                self.inner.style.border_edges = None;
                self.inner.style.border_color = color;
                self
            }
            /// Set explicit per-side border widths `[top, right, bottom, left]`.
            pub fn border_edges(mut self, edges: [f32; 4], color: Color) -> Self {
                self.inner.style.border_edges = Some(edges);
                self.inner.style.border_color = color;
                self
            }
            pub fn border_top(mut self, width: f32, color: Color) -> Self {
                let mut edges = self
                    .inner
                    .style
                    .border_edges
                    .unwrap_or([self.inner.style.border_width; 4]);
                edges[0] = width;
                self.inner.style.border_edges = Some(edges);
                self.inner.style.border_color = color;
                self
            }
            pub fn border_right(mut self, width: f32, color: Color) -> Self {
                let mut edges = self
                    .inner
                    .style
                    .border_edges
                    .unwrap_or([self.inner.style.border_width; 4]);
                edges[1] = width;
                self.inner.style.border_edges = Some(edges);
                self.inner.style.border_color = color;
                self
            }
            pub fn border_bottom(mut self, width: f32, color: Color) -> Self {
                let mut edges = self
                    .inner
                    .style
                    .border_edges
                    .unwrap_or([self.inner.style.border_width; 4]);
                edges[2] = width;
                self.inner.style.border_edges = Some(edges);
                self.inner.style.border_color = color;
                self
            }
            pub fn border_left(mut self, width: f32, color: Color) -> Self {
                let mut edges = self
                    .inner
                    .style
                    .border_edges
                    .unwrap_or([self.inner.style.border_width; 4]);
                edges[3] = width;
                self.inner.style.border_edges = Some(edges);
                self.inner.style.border_color = color;
                self
            }
            /// Set line height as a font-size multiplier (e.g. `1.4`).
            pub fn line_height(mut self, factor: f32) -> Self {
                self.inner.style.line_height = Some((factor, true));
                self
            }
            /// Set an absolute line height in logical pixels.
            pub fn line_height_px(mut self, px: f32) -> Self {
                self.inner.style.line_height = Some((px, false));
                self
            }
            /// Set extra tracking between glyphs in logical pixels.
            pub fn letter_spacing(mut self, px: f32) -> Self {
                self.inner.style.letter_spacing = px;
                self
            }
            /// Enable OpenType tabular figures (`tnum`) for aligned numeric columns.
            pub fn tabular_nums(mut self, enabled: bool) -> Self {
                self.inner.style.tabular_nums = enabled;
                self
            }
            pub fn hover_background(mut self, color: Color) -> Self {
                self.inner.style.hover_background = Some(color);
                self
            }
            pub fn pressed_background(mut self, color: Color) -> Self {
                self.inner.style.pressed_background = Some(color);
                self
            }
            pub fn min_height(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_dimension("min_height", value.into());
                self
            }
            pub fn height(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_dimension("height", value.into());
                self
            }
            /// Move the rendered node from its layout position, preserving
            /// the resting text raster phase during fractional translation.
            pub fn translate(mut self, x: f32, y: f32) -> Self {
                self.inner.style.translate = [x, y];
                self
            }
            pub fn scale(mut self, x: f32, y: f32) -> Self {
                self.inner.style.scale = [x, y];
                self
            }
            /// Override the platform cursor while this control is hovered or pressed.
            pub fn cursor(mut self, cursor: crate::CursorStyle) -> Self {
                self.inner.style.cursor = Some(cursor);
                self
            }
            pub fn corner_smoothing(mut self, value: f32) -> Self {
                self.inner.style.corner_smoothing = value;
                self
            }
            pub fn elevation(mut self, elevation: crate::Elevation) -> Self {
                elevation.apply(&mut self.inner.style);
                self
            }
            /// Add an inner shadow clipped to the control contour.
            pub fn inset_shadow(mut self, shadow: crate::BoxShadow) -> Self {
                self.inner.style.inset_shadow = Some(shadow);
                self
            }
            /// Clear contact, ambient and inset shadows.
            pub fn no_shadow(mut self) -> Self {
                self.inner.style.shadow = None;
                self.inner.style.ambient_shadow = None;
                self.inner.style.inset_shadow = None;
                self
            }
            /// Blur this node and its content, in logical Gaussian sigma units.
            pub fn blur(mut self, sigma: f32) -> Self {
                self.inner.style.foreground_blur = sigma;
                self
            }
            /// Add a broad ambient shadow beneath the primary contact shadow.
            pub fn ambient_shadow(mut self, shadow: crate::BoxShadow) -> Self {
                self.inner.style.ambient_shadow = Some(shadow);
                self
            }
            /// An outer box shadow, excluded from the control interior.
            pub fn shadow(mut self, shadow: crate::BoxShadow) -> Self {
                self.inner.style.shadow = Some(shadow);
                self
            }
            pub fn radius(mut self, px: f32) -> Self {
                self.inner.style.radius = px;
                self.inner.style.corner_radii = None;
                self
            }
            /// Set explicit per-corner radii.
            pub fn corner_radii(mut self, radii: crate::CornerRadii) -> Self {
                self.inner.style.corner_radii = Some(radii);
                self
            }
            pub fn radius_corners(
                mut self,
                top_left: f32,
                top_right: f32,
                bottom_right: f32,
                bottom_left: f32,
            ) -> Self {
                self.inner.style.corner_radii = Some(crate::CornerRadii::new(
                    top_left,
                    top_right,
                    bottom_right,
                    bottom_left,
                ));
                self
            }
            pub fn radius_top(mut self, px: f32) -> Self {
                self.inner.style.corner_radii = Some(crate::CornerRadii::top(px));
                self
            }
            pub fn radius_bottom(mut self, px: f32) -> Self {
                self.inner.style.corner_radii = Some(crate::CornerRadii::bottom(px));
                self
            }
            pub fn radius_left(mut self, px: f32) -> Self {
                self.inner.style.corner_radii = Some(crate::CornerRadii::left(px));
                self
            }
            pub fn radius_right(mut self, px: f32) -> Self {
                self.inner.style.corner_radii = Some(crate::CornerRadii::right(px));
                self
            }
            /// Paint a two-stop linear gradient background (`angle_deg`: 0 up, 90 right, 180 down).
            pub fn background_gradient(mut self, angle_deg: f32, start: Color, end: Color) -> Self {
                self.inner.style.background_gradient =
                    Some(crate::LinearGradient::new(angle_deg, start, end));
                self
            }
            /// Tint only the background, preserving opaque control content.
            pub fn background_alpha(mut self, alpha: f32) -> Self {
                self.inner.style.background_alpha = alpha;
                self
            }
            /// Tint only the border, preserving opaque control content.
            pub fn border_alpha(mut self, alpha: f32) -> Self {
                self.inner.style.border_alpha = alpha;
                self
            }
            /// Lock width and height to exact pixel dimensions with `shrink(0.)`.
            pub fn fixed_size(self, width: f32, height: f32) -> Self {
                self.width(width)
                    .min_width(width)
                    .max_width(width)
                    .height(height)
                    .min_height(height)
                    .max_height(height)
                    .shrink(0.)
            }
            /// Lock width and height to a fixed square of `size` pixels with `shrink(0.)`.
            pub fn square(self, size: f32) -> Self {
                self.fixed_size(size, size)
            }
            pub fn background(mut self, color: Color) -> Self {
                self.inner.style.background = Some(color);
                self
            }
            pub fn motion(self, preset: Motion) -> Self {
                self.transition(preset.duration_ms())
            }
            pub fn enter_from(mut self, presentation: crate::Presentation) -> Self {
                self.inner.style.enter_from = Some(presentation);
                self
            }

            pub fn transition(mut self, milliseconds: u16) -> Self {
                self.inner.style.transition_ms = milliseconds;
                self
            }
            pub fn width(mut self, value: impl Into<crate::Length>) -> Self {
                self.inner.style.set_dimension("width", value.into());
                self
            }
        }
    };
}
common!(Input);
common!(Text);
common!(Button);
common!(ButtonBase);
common!(Toggle);
impl<'u, 'e, 't> Button<'u, 'e, 't> {
    /// Request keyboard focus when this enabled button is first mounted.
    pub fn autofocus(mut self, enabled: bool) -> Self {
        self.inner.autofocus = enabled;
        self
    }

    pub(crate) fn composite_item(mut self) -> Self {
        self.inner.style.tab_stop = false;
        self.inner.style.pointer_keeps_focus = true;
        self
    }

    pub(crate) fn semantic_selected(mut self, selected: bool) -> Self {
        self.inner.style.selected = Some(selected);
        self
    }

    pub(crate) fn popup_trigger(mut self, anchor: u64, expanded: bool) -> Self {
        self.inner.style.anchor_id = Some(anchor);
        self.inner.style.expanded = Some(expanded);
        self
    }

    /// Attach a native menu to a themed button with custom content.
    pub fn native_menu(
        mut self,
        label: &str,
        build: impl FnOnce(&mut UiContext<'_>),
        items: impl FnOnce() -> Vec<crate::ContextMenuItem>,
    ) -> Option<crate::ContextMenuSelection> {
        self.inner.native_menu(label, true, build, items)
    }

    /// Paint scene-backed glass beneath sharp button content. Primary buttons
    /// tint the material with the accent; disabled materials use an opaque fallback.
    /// Hover and press adjust the material without changing layout or hit testing.
    pub fn material(mut self, material: crate::LiquidGlass) -> Self {
        self.inner.material = Some(material);
        self
    }
    /// Alignment of shortcut text/icon content along the button's main axis.
    pub fn justify(mut self, value: Justify) -> Self {
        self.inner.style.justify = Some(value);
        self
    }
    /// Standard text content; shares the same container as custom children.
    pub fn text(mut self, text: impl Into<Cow<'t, str>>) -> Self {
        self.inner.text = text.into();
        self
    }
    pub(crate) fn joined_face(mut self, face: JoinedButtonFace) -> Self {
        style_joined_button(&mut self.inner.style, face, false);
        self
    }

    pub(crate) fn joined_menu_arrow(mut self, face: JoinedButtonFace) -> Self {
        let metrics = self
            .inner
            .ui
            .as_ref()
            .expect("button context")
            .theme()
            .metrics;
        style_joined_menu_arrow(&mut self.inner.style, metrics, face);
        self
    }
    /// Decorative leading icon, sized to match the button's text.
    pub fn icon(mut self, asset: &crate::SvgAsset) -> Self {
        self.icon = Some(*asset);
        self
    }
    /// Accessible name override, required for a button with only an icon.
    pub fn aria_label(mut self, label: impl Into<Cow<'t, str>>) -> Self {
        self.accessible_name = Some(label.into());
        self
    }
    /// Custom content replaces shortcut content. An explicit accessible name wins.
    pub fn children<R>(mut self, build: impl FnOnce(&mut UiContext<'_>) -> R) -> InnerResponse<R> {
        let name = self
            .accessible_name
            .take()
            .unwrap_or_else(|| std::mem::take(&mut self.inner.text));
        self.inner.children(&name, true, build)
    }
    fn finish(&mut self) -> Response {
        let text = std::mem::take(&mut self.inner.text);
        let name = self.accessible_name.take();
        let icon = self.icon.take();
        self.inner
            .children(name.as_deref().unwrap_or(&text), true, |cx| {
                if let Some(asset) = icon {
                    let size = cx.theme().metrics.control_icon() as f32;
                    cx.svg(&asset)
                        .key(Key::Static("__button_icon"))
                        .size(size, size);
                }
                if !text.is_empty() {
                    cx.text(text.as_ref())
                        .key(Key::Static("__button_text"))
                        .min_width(0.)
                        .ellipsis(true);
                }
            })
            .response
    }
    pub fn primary(mut self) -> Self {
        let ui = self.inner.ui.as_ref().expect("button context");
        let accented = ui.theme().emphasizes_primary(ui.window_active());
        let style = &mut self.inner.style;
        style.background = Some(if accented {
            Color::Accent
        } else {
            Color::Control
        });
        style.hover_background = Some(if accented {
            Color::AccentHover
        } else {
            Color::ControlHover
        });
        style.pressed_background = Some(if accented {
            Color::AccentPressed
        } else {
            Color::ControlPressed
        });
        style.declare_foreground(if accented {
            Color::OnAccent
        } else {
            Color::Foreground
        });
        style.border_width = if accented { 0. } else { 1. };
        if !accented {
            style.border_color = Color::Border;
        }
        if !accented && !self.primary {
            let crate::Edges {
                top,
                right,
                bottom,
                left,
            } = style.resolved_edges("padding");
            let inset = |padding| match padding {
                crate::Length::Px(value) => crate::Length::Px((value - 1.).max(0.)),
                other => other,
            };
            style.set_edges(
                "padding",
                crate::Edges::new(inset(top), inset(right), inset(bottom), inset(left)),
            );
        }
        self.primary = true;
        self
    }
    /// MyGO toolbar appearance: transparent at rest, filled on hover or press.
    pub fn ghost(mut self) -> Self {
        self.inner.style.background = None;
        self.inner.style.hover_background = Some(Color::ControlHover);
        self.inner.style.pressed_background = Some(Color::ControlPressed);
        self.inner.style.border_width = 0.;
        self
    }
    /// Secondary action appearance: subtle filled surface with a 1 px hairline
    /// border so non-primary actions remain visibly clickable at rest.
    pub fn secondary(mut self) -> Self {
        let style = &mut self.inner.style;
        style.background = Some(Color::Control);
        style.hover_background = Some(Color::ControlHover);
        style.pressed_background = Some(Color::ControlPressed);
        style.declare_foreground(Color::Foreground);
        style.border_width = 1.;
        style.border_edges = None;
        style.border_color = Color::Border;
        self
    }
    /// Destructive action appearance using `Color::Danger` with theme-derived
    /// hover and pressed fills.
    pub fn danger(mut self) -> Self {
        let theme = self.inner.ui.as_ref().expect("button context").theme();
        let hover = theme.blend(Color::Danger, Color::Foreground, 0.12);
        let pressed = theme.blend(Color::Danger, Color::Foreground, 0.22);
        let style = &mut self.inner.style;
        style.background = Some(Color::Danger);
        style.hover_background = Some(hover);
        style.pressed_background = Some(pressed);
        style.declare_foreground(Color::OnAccent);
        style.border_width = 0.;
        style.border_edges = None;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.inner.style.disabled |= disabled;
        self
    }
    pub fn response(mut self) -> Response {
        self.finish()
    }
    pub fn clicked(self) -> bool {
        self.response().clicked()
    }
}

impl crate::ImplicitKey for Text<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
impl Text<'_, '_, '_> {
    pub(crate) fn finish_entity(mut self) -> crate::Entity {
        self.inner.finish().0
    }

    pub(crate) fn semantic_hidden(mut self) -> Self {
        self.inner.style.semantic_hidden = true;
        self
    }

    /// Hero/display typography scaled from the active theme's base font size.
    pub fn hero(mut self) -> Self {
        let base = self
            .inner
            .ui
            .as_ref()
            .expect("text context")
            .theme()
            .metrics
            .font_size;
        self.inner.style.declare_font_size(base.saturating_add(13));
        self.inner.style.declare_font_weight(700);
        self.inner.style.line_height = Some((1.15, true));
        self.inner.style.letter_spacing = -0.4;
        self
    }

    /// Page or detail-header title typography.
    pub fn title(mut self) -> Self {
        let base = self
            .inner
            .ui
            .as_ref()
            .expect("text context")
            .theme()
            .metrics
            .font_size;
        self.inner.style.declare_font_size(base.saturating_add(7));
        self.inner.style.declare_font_weight(700);
        self.inner.style.line_height = Some((1.22, true));
        self.inner.style.letter_spacing = -0.2;
        self
    }

    /// Section heading typography.
    pub fn heading(mut self) -> Self {
        let base = self
            .inner
            .ui
            .as_ref()
            .expect("text context")
            .theme()
            .metrics
            .font_size;
        self.inner.style.declare_font_size(base.saturating_add(3));
        self.inner.style.declare_font_weight(650);
        self.inner.style.line_height = Some((1.3, true));
        self
    }

    /// Compact subheading or card-header typography.
    pub fn subheading(mut self) -> Self {
        let base = self
            .inner
            .ui
            .as_ref()
            .expect("text context")
            .theme()
            .metrics
            .font_size;
        self.inner.style.declare_font_size(base);
        self.inner.style.declare_font_weight(600);
        self.inner.style.line_height = Some((1.35, true));
        self
    }

    /// Standard body copy with comfortable reading line height.
    pub fn body(mut self) -> Self {
        let base = self
            .inner
            .ui
            .as_ref()
            .expect("text context")
            .theme()
            .metrics
            .font_size;
        self.inner.style.declare_font_size(base);
        self.inner.style.declare_font_weight(400);
        self.inner.style.line_height = Some((1.45, true));
        self
    }

    /// Quiet secondary caption typography.
    pub fn caption(mut self) -> Self {
        let label = self
            .inner
            .ui
            .as_ref()
            .expect("text context")
            .theme()
            .metrics
            .label_size;
        self.inner.style.declare_font_size(label);
        self.inner.style.declare_font_weight(400);
        self.inner.style.declare_foreground(Color::Muted);
        self.inner.style.line_height = Some((1.35, true));
        self
    }

    /// Quiet eyebrow/section label with subtle positive tracking.
    pub fn overline(mut self) -> Self {
        let label = self
            .inner
            .ui
            .as_ref()
            .expect("text context")
            .theme()
            .metrics
            .label_size;
        self.inner
            .style
            .declare_font_size(label.saturating_sub(1).max(10));
        self.inner.style.declare_font_weight(650);
        self.inner.style.declare_foreground(Color::Muted);
        self.inner.style.letter_spacing = 0.5;
        self
    }

    /// Monospace typography with tabular numerals enabled for codes, keys, and metrics.
    pub fn mono(mut self) -> Self {
        self.inner
            .style
            .declare_font_family(crate::FontFamily::Monospace);
        self.inner.style.tabular_nums = true;
        self
    }
}
impl crate::ImplicitKey for Button<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
impl crate::ImplicitKey for ButtonBase<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
impl Drop for Button<'_, '_, '_> {
    fn drop(&mut self) {
        if self.inner.ui.is_some() {
            self.finish();
        }
    }
}

/// An unlabeled visual checkbox with an accessible name and a caller-owned value.
pub struct CheckboxIndicator<'u, 'e, 't> {
    pub(super) inner: Leaf<'u, 'e, 't>,
}

impl crate::ImplicitKey for CheckboxIndicator<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }

    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}

impl CheckboxIndicator<'_, '_, '_> {
    /// Expose the checked state without accepting pointer, keyboard or semantic activation.
    pub fn read_only(mut self, value: bool) -> Self {
        self.inner.style.checkbox_read_only = value;
        self.inner.style.tab_stop = !value;
        self
    }

    /// Return whether the user requested a change. The caller supplies the displayed value.
    pub fn clicked(mut self) -> bool {
        self.inner.finish().1
    }
}

/// A controlled switch or checkbox. Configuration is applied before input is consumed.
/// Dropping the builder also submits it and updates the borrowed value synchronously.
pub struct Toggle<'u, 'e, 't> {
    pub(super) inner: Leaf<'u, 'e, 't>,
    pub(super) value: ToggleValue<'t>,
}
pub(super) enum ToggleValue<'t> {
    Bool(&'t mut bool),
    Check(&'t mut CheckState),
}

/// The three states of a checkbox. Activating Mixed selects it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    #[default]
    Off,
    On,
    Mixed,
}

impl crate::ImplicitKey for Toggle<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
impl Toggle<'_, '_, '_> {
    /// Set whether the framework draws the keyboard-focus ring for this toggle.
    pub fn focus_ring(mut self, enabled: bool) -> Self {
        self.inner.style.suppress_focus_ring = !enabled;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.inner.style.disabled |= disabled;
        self
    }
    /// Space between the indicator and the label.
    pub fn gap(mut self, pixels: u16) -> Self {
        self.inner.style.gap = pixels as f32;
        self
    }
    fn finish(&mut self, ui: &mut UiContext<'_>) -> (Entity, ToggleResponse) {
        let enabled = !self.inner.style.disabled && !ui.inherited.disabled;
        let focused = ui.engine.focused();
        let (entity, changed, state) = match &mut self.value {
            ToggleValue::Bool(value) => {
                let (entity, changed) = self.inner.finish_controlled(ui, Some(value));
                let state = if **value {
                    CheckState::On
                } else {
                    CheckState::Off
                };
                (entity, changed, state)
            }
            ToggleValue::Check(value) => {
                let mut checked = **value == CheckState::On;
                let (entity, changed) = self.inner.finish_controlled(ui, Some(&mut checked));
                if changed {
                    **value = if checked {
                        CheckState::On
                    } else {
                        CheckState::Off
                    };
                }
                (entity, changed, **value)
            }
        };
        (
            entity,
            ToggleResponse {
                changed,
                state,
                enabled,
                focused: focused == Some(entity),
            },
        )
    }
    /// Compose a custom face using the current state, including input from this frame.
    pub fn children<R>(mut self, build: impl FnOnce(&mut UiContext<'_>, ToggleResponse) -> R) -> R {
        let ui = self.inner.ui.take().expect("toggle context");
        let (entity, response) = self.finish(ui);
        ui.with_parent(entity, self.inner.style, true, |cx| build(cx, response))
    }

    pub fn response(mut self) -> ToggleResponse {
        let ui = self.inner.ui.take().expect("toggle context");
        self.finish(ui).1
    }
    pub fn changed(self) -> bool {
        self.response().changed()
    }
}
impl Drop for Toggle<'_, '_, '_> {
    fn drop(&mut self) {
        if let Some(ui) = self.inner.ui.take() {
            self.finish(ui);
        }
    }
}
/// Copied result; retains neither the context nor the controlled value's borrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleResponse {
    changed: bool,
    state: CheckState,
    enabled: bool,
    focused: bool,
}
impl ToggleResponse {
    pub const fn changed(self) -> bool {
        self.changed
    }
    pub const fn checked(self) -> bool {
        matches!(self.state, CheckState::On)
    }
    pub const fn check_state(self) -> CheckState {
        self.state
    }
    pub const fn enabled(self) -> bool {
        self.enabled
    }
    /// Whether the backend had this control focused when it was declared.
    pub const fn focused(self) -> bool {
        self.focused
    }
}

/// Decorative SVG with an explicit display size; source colors are preserved.
pub struct Svg<'u, 'e> {
    pub(super) label: Option<String>,
    pub(super) inner: Leaf<'u, 'e, 'static>,
}

/// A decoded raster image. The asset's encoded bytes are carried hex-encoded
/// in the node's text; the backend decodes and caches by content.
pub struct Image<'u, 'e> {
    pub(crate) bitmap: Option<crate::Bitmap>,
    pub(super) label: Option<String>,
    pub(super) inner: Leaf<'u, 'e, 'u>,
}
impl crate::ImplicitKey for Image<'_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
macro_rules! image_placement {
    () => {
        /// Crossfade when the retained picture changes. Icons also shrink
        /// and grow about their center unless reduced motion is enabled.
        pub fn content_transition(mut self) -> Self {
            self.inner.style.image_placement.animate_replacement = true;
            self
        }
        /// Scale and crop the image within its box. Defaults to contain.
        pub fn fit(mut self, fit: crate::ImageFit) -> Self {
            self.inner.style.image_placement.fit = fit;
            self
        }

        /// Fractions of the free space, measured from the top-left.
        pub fn object_position(mut self, x: f32, y: f32) -> Self {
            assert!(
                x.is_finite() && y.is_finite(),
                "image position must be finite"
            );
            self.inner.style.image_placement.position = [x, y];
            self
        }

        /// Use this aspect ratio when layout resolves an automatic axis.
        pub fn aspect_ratio(mut self, ratio: f32) -> Self {
            self.inner.style.layout.aspect_ratio = Some(ratio);
            self
        }
        /// Display the sampled image in shades of gray while preserving alpha.
        pub fn grayscale(mut self, enabled: bool) -> Self {
            self.inner.style.image_placement.grayscale = enabled;
            self
        }

        /// Round the visible picture after fitting.
        pub fn radius(mut self, radius: f32) -> Self {
            self.inner.style.radius = radius;
            self
        }
    };
}
impl Drop for Image<'_, '_> {
    fn drop(&mut self) {
        let Some(ui) = self.inner.ui.take() else {
            return;
        };
        let label = self.label.as_deref().unwrap_or("");
        let (entity, _) = self.inner.finish_controlled(ui, None);
        ui.engine.set_bitmap(entity, self.bitmap.take());
        ui.engine
            .nodes
            .get_mut(entity)
            .unwrap()
            .set_semantic_label(label);
    }
}
impl Image<'_, '_> {
    image_placement!();
    /// Give assistive technology a name for this picture.
    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self.inner.style.role = Some(crate::WidgetRole::Image);
        self
    }
    pub(crate) fn network_style(
        mut self,
        opacity: f32,
        placeholder: Option<Color>,
        max_side: u32,
    ) -> Self {
        self.inner.style.role = Some(crate::WidgetRole::Image);
        self.inner.style.opacity = opacity;
        self.inner.style.background = placeholder;
        self.inner.style.image_placement.max_side = if max_side == 0 { 2048 } else { max_side };
        self
    }
    pub(crate) fn semantic_hidden(mut self, hidden: bool) -> Self {
        self.inner.style.semantic_hidden = hidden;
        self
    }
    /// Fill the display box, center-cropping the image at its original aspect ratio.
    pub fn cover(self) -> Self {
        self.fit(crate::ImageFit::Cover)
    }
    /// Display size in logical pixels. Images are contained by default.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.inner.style.width = Some(width);
        self.inner.style.height = Some(height);
        self
    }
    /// The declared display width, when set.
    pub fn width(&self) -> Option<f32> {
        self.inner.style.width
    }
    /// The declared display height, when set.
    pub fn height(&self) -> Option<f32> {
        self.inner.style.height
    }
}
impl crate::ImplicitKey for Svg<'_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
impl Drop for Svg<'_, '_> {
    fn drop(&mut self) {
        let Some(ui) = self.inner.ui.take() else {
            return;
        };
        let (entity, _) = self.inner.finish_controlled(ui, None);
        ui.engine
            .nodes
            .get_mut(entity)
            .unwrap()
            .set_semantic_label(self.label.as_deref().unwrap_or(""));
    }
}
impl Svg<'_, '_> {
    image_placement!();
    /// Override the font size used for the natural height of an icon.
    pub fn font_size(mut self, size: u16) -> Self {
        self.inner.style.declare_font_size(size);
        self
    }
    /// Rotate the artwork clockwise about its center without changing layout.
    pub fn rotate(mut self, degrees: f32) -> Self {
        assert!(degrees.is_finite(), "SVG rotation must be finite");
        self.inner.style.image_placement.rotation_ticks =
            (degrees.rem_euclid(360.) * 16.).round() as u16 % 5760;
        self
    }
    /// Expose this graphic as a named image to assistive technology.
    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        let named = !label.is_empty();
        self.inner.style.role = named.then_some(crate::WidgetRole::Image);
        self.inner.style.semantic_hidden = !named && self.inner.style.image_placement.icon_mask;
        self.label = named.then_some(label);
        self
    }
    pub(crate) fn into_icon(mut self) -> Self {
        self.inner.style.image_placement.icon_mask = true;
        self.inner.style.semantic_hidden = true;
        self
    }
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.inner.key = key.into();
        self
    }
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.inner.style.width = Some(width);
        self.inner.style.height = Some(height);
        self
    }
    pub fn width_percent(mut self, value: f32) -> Self {
        self.inner
            .style
            .set_dimension("width", crate::Length::Percent(value));
        self
    }
    /// Set the icon foreground, or resolve currentColor in a full-color SVG.
    pub fn color(mut self, color: Color) -> Self {
        self.inner.style.declare_foreground(color);
        self
    }
    pub fn opacity(mut self, value: f32) -> Self {
        self.inner.style.opacity = value;
        self
    }
    pub fn motion(mut self, preset: Motion) -> Self {
        self.inner.style.transition_ms = preset.duration_ms();
        self
    }
}

/// Event result copied out of a declaration; it retains no Ui borrow or callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Response {
    hovered: bool,
    clicked: bool,
    enabled: bool,
    focused: bool,
}
impl Response {
    pub(crate) const fn new(clicked: bool, enabled: bool, hovered: bool, focused: bool) -> Self {
        Self {
            clicked,
            enabled,
            hovered,
            focused,
        }
    }
    pub const fn clicked(self) -> bool {
        self.clicked
    }
    /// Persistent pointer-over state. Independent of clicked, which can also
    /// come from keyboard/accessibility activation. Repeated reads do not consume it.
    pub const fn hovered(self) -> bool {
        self.hovered
    }
    pub const fn enabled(self) -> bool {
        self.enabled
    }
    /// Whether the backend had this control focused when it was declared.
    pub const fn focused(self) -> bool {
        self.focused
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InnerResponse<R> {
    pub inner: R,
    pub response: Response,
}
impl<R> InnerResponse<R> {
    /// Whether the composed control was activated. This mirrors MyGO's
    /// `Element.Clicked` without exposing the nested response for common use.
    pub const fn clicked(&self) -> bool {
        self.response.clicked()
    }
    pub const fn hovered(&self) -> bool {
        self.response.hovered()
    }
    pub const fn enabled(&self) -> bool {
        self.response.enabled()
    }
    pub const fn focused(&self) -> bool {
        self.response.focused()
    }
}

/// Shared face and edge geometry for both halves of a split button.
#[derive(Clone, Copy)]
pub(crate) struct JoinedButtonFace {
    pub(crate) primary: bool,
    pub(crate) accented: bool,
    pub(crate) toolbar: bool,
    pub(crate) direction: crate::Direction,
}

/// A segment paints interaction over its parent's shared button surface.
fn style_joined_button(style: &mut Style, face: JoinedButtonFace, arrow: bool) {
    style.background = None;
    style.border_width = 0.;
    let outer_right = (face.direction == crate::Direction::Rtl) != arrow;
    let edge = crate::JoinedEdge::new(outer_right, !face.toolbar && !face.accented);
    let border_width = edge.border_width();
    style.radius = (style.radius - border_width).max(0.);
    style.layout.joined_edge = Some(edge);
    if border_width > 0. {
        // The shared one-point border belongs to the outer control.
        style.min_height = style.min_height.map(|height| (height - 2.).max(0.));
        if face.primary {
            style.set_edge(
                "padding",
                if outer_right { "right" } else { "left" },
                crate::Length::Px((style.horizontal_padding() - 1.).max(0.)),
            );
        }
    }
    style.hover_background = Some(if face.accented {
        Color::AccentHover
    } else if face.toolbar {
        Color::ControlPressed
    } else {
        Color::ControlHover
    });
    style.pressed_background = Some(if face.accented {
        Color::AccentPressed
    } else {
        Color::ControlPressed
    });
    if face.accented {
        style.declare_foreground(Color::OnAccent);
    }
}

pub(crate) fn style_joined_menu_arrow(
    style: &mut Style,
    metrics: crate::Metrics,
    face: JoinedButtonFace,
) {
    style.width = None;
    style.height = None;
    style.padding_x = Some(f32::from(metrics.space(2)));
    style_joined_button(style, face, true);
}

pub(super) fn style_input(style: &mut Style, theme: Theme) {
    let m = theme.metrics;
    m.apply_control_frame(style);
    style.padding_x = Some(f32::from(m.spacing) * 2.5);
    style.border_width = 1.;
    style.background = Some(Color::Panel);
}

/// Visual contexts for the same composed button, following MyGO styleButton.
/// Kept outside widgets so shortcut and custom-content buttons share it.
pub(crate) enum ButtonAppearance {
    Ordinary,
    Toolbar,
    Segment(bool),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonContext {
    Ordinary,
    Toolbar,
    Segment { equal: bool },
}

impl ButtonContext {
    pub(crate) const fn appearance(self, pressed: bool) -> ButtonAppearance {
        match self {
            Self::Ordinary => ButtonAppearance::Ordinary,
            Self::Toolbar => ButtonAppearance::Toolbar,
            Self::Segment { .. } => ButtonAppearance::Segment(pressed),
        }
    }

    pub(crate) fn apply_distribution(self, style: &mut Style) {
        if self == (Self::Segment { equal: true }) {
            style.set_dimension("width", crate::Length::Px(0.));
            style.set_dimension("min_width", crate::Length::Px(0.));
            style.grow = 1.;
        }
    }
}

pub(crate) fn style_button(style: &mut Style, theme: Theme, appearance: ButtonAppearance) {
    let m = theme.metrics;
    m.apply_control_frame(style);
    style.padding_x = Some(m.spacing as f32 * 3.5);
    style.gap = m.spacing as f32 * 1.5;
    style.border_width = 1.;
    style.background = Some(Color::Control);
    style.hover_background = Some(Color::ControlHover);
    style.pressed_background = Some(Color::ControlPressed);
    match appearance {
        ButtonAppearance::Ordinary => {
            // Infer native faces from the untouched base color. An explicit
            // application background then keeps its own look, as MyGO does.
            style.hover_background = None;
            style.pressed_background = None;
        }
        ButtonAppearance::Toolbar => {
            style.padding_x = Some(m.spacing as f32 * 2.5);
            style.background = None;
            style.border_width = 0.;
        }
        ButtonAppearance::Segment(on) => {
            style.padding_y = Some(f32::from(m.spacing));
            style.padding_x = Some(f32::from(m.space(3)));
            style.radius = (f32::from(m.radius) - f32::from(m.spacing) * 0.5).max(0.);
            style.min_height = None;
            style.border_width = 0.;
            style.background = on.then_some(if theme.is_dark() {
                Color::ControlPressed
            } else {
                Color::Surface
            });
            if on {
                // A chosen segment keeps its raised face while hovered.
                style.hover_background = style.background;
                style.pressed_background = style.background;
                style.shadow = Some(BoxShadow {
                    offset_x: 0.,
                    offset_y: 1.,
                    blur: 2.,
                    spread: 0.,
                    color: Color::Literal(0),
                    opacity: 0.12,
                });
            }
        }
    }
}

pub struct ButtonBase<'u, 'e, 't> {
    pub(super) inner: Leaf<'u, 'e, 't>,
    pub(super) styled: bool,
}
impl ButtonBase<'_, '_, '_> {
    /// Request keyboard focus when this enabled button is first mounted.
    pub fn autofocus(mut self, enabled: bool) -> Self {
        self.inner.autofocus = enabled;
        self
    }

    pub(crate) fn table_column(mut self, column: u64, control: crate::TableColumnControl) -> Self {
        self.inner.style.table_column_control = Some((column, control));
        self
    }

    pub(crate) fn table_column_index(mut self, index: usize) -> Self {
        self.inner.style.table_column_index = Some(index);
        self
    }

    pub(crate) fn table_sort(mut self, descending: Option<bool>) -> Self {
        self.inner.style.table_sort_descending = descending;
        self
    }
    pub(crate) fn collection_disclosure(mut self) -> Self {
        self.inner.style.collection_disclosure = true;
        self.keep_pointer_focus()
            .tab_stop(false)
            .semantic_hidden(true)
    }
    pub(crate) fn toggle_appearance(mut self, context: ButtonContext, on: bool) -> Self {
        let theme = self.inner.ui.as_ref().expect("button context").theme();
        style_button(&mut self.inner.style, theme, context.appearance(on));
        if on && !matches!(context, ButtonContext::Segment { .. }) {
            self.inner.style.background = Some(Color::ControlPressed);
            self.inner.style.hover_background = Some(Color::ControlPressed);
            self.inner.style.pressed_background = Some(Color::ControlPressed);
        }
        context.apply_distribution(&mut self.inner.style);
        self.styled = true;
        self
    }

    pub(crate) fn accessible_label(mut self, label: &'_ str) -> Self {
        self.inner.text = Cow::Owned(label.to_owned());
        self
    }
    pub(crate) fn double_click_activation(mut self) -> Self {
        self.inner.style.double_click_activation = true;
        self
    }

    /// A segment is an ordinary button with a different face, not another
    /// interaction implementation. All focus/disabled/motion stays shared.
    pub(crate) fn segment(mut self, selected: bool) -> Self {
        let theme = self.inner.ui.as_ref().expect("button context").theme();
        style_button(
            &mut self.inner.style,
            theme,
            ButtonAppearance::Segment(selected),
        );
        self.styled = true;
        self
    }

    pub(crate) fn distribute(mut self, context: ButtonContext) -> Self {
        context.apply_distribution(&mut self.inner.style);
        self
    }

    /// Scene-backed glass for custom button content, with native button semantics.
    pub fn material(mut self, material: crate::LiquidGlass) -> Self {
        self.inner.material = Some(material);
        self
    }
    pub(crate) fn semantic_role(mut self, role: crate::WidgetRole) -> Self {
        self.inner.style.role = Some(role);
        self
    }

    /// Activate using the pointer without moving focus out of an editor.
    pub fn keep_pointer_focus(mut self) -> Self {
        self.inner.style.pointer_keeps_focus = true;
        self
    }

    pub(crate) fn track_pointer_drag(mut self) -> Self {
        self.inner.style.tracks_pointer_drag = true;
        self
    }

    /// Make this a pointer drag handle without moving keyboard focus on press.
    pub fn pointer_drag_handle(self) -> Self {
        self.track_pointer_drag()
            .keep_pointer_focus()
            .tab_stop(false)
    }

    pub(crate) fn tab_stop(mut self, value: bool) -> Self {
        self.inner.style.tab_stop = value;
        self
    }

    pub(crate) fn semantic_hidden(mut self, value: bool) -> Self {
        self.inner.style.semantic_hidden = value;
        self
    }

    pub(crate) fn tree_branch(mut self, open: &mut bool) -> Self {
        let ui = self.inner.ui.as_deref_mut().expect("tree row context");
        if !self.inner.style.disabled
            && !ui.inherited.disabled
            && let Some(entity) = ui.engine.find_identity(Identity {
                parent: ui.parent,
                key: self.inner.key,
                scope: ui.scope,
            })
        {
            for event in ui.engine.take_collection_events(entity) {
                if let crate::CollectionEvent::TreeExpansion(expanded) = event {
                    *open = expanded;
                }
            }
        }
        self.inner.style.layout.tree_managed_disclosure = true;
        self.expanded(*open)
    }

    pub(crate) fn tree_depth(mut self, depth: usize) -> Self {
        self.inner.style.tree_depth = Some(depth.min(u16::MAX as usize) as u16);
        self
    }

    /// Use this button's bounds to position a separate popup.
    pub fn popover_anchor(self, anchor: crate::PopoverAnchor) -> Self {
        self.anchored(anchor.0)
    }

    /// Attach an application-styled context menu to this button.
    pub fn context_menu_anchor(mut self, anchor: crate::PopoverAnchor) -> Self {
        self.inner.style.layout.drawn_context_target = true;
        self.popover_anchor(anchor)
    }

    pub(crate) fn anchored(mut self, anchor: u64) -> Self {
        self.inner.style.anchor_id = Some(anchor);
        self
    }

    /// Bind disclosure state and build the button face with the result of this frame's input.
    pub fn disclosure_children<R>(
        mut self,
        open: &mut bool,
        build: impl FnOnce(&mut UiContext<'_>, bool) -> R,
    ) -> InnerResponse<R> {
        self.inner.style.expanded = Some(*open);
        let name = std::mem::take(&mut self.inner.text);
        self.inner
            .children_with_response(&name, self.styled, |cx, response| {
                if response.clicked() {
                    *open = !*open;
                    let node = cx
                        .engine
                        .nodes
                        .get_mut(cx.parent)
                        .expect("mounted disclosure");
                    node.style.expanded = Some(*open);
                    node.pending_changes |= Changes::SEMANTICS;
                }
                build(cx, *open)
            })
    }

    /// Expose disclosure state to assistive technology.
    pub fn expanded(mut self, value: bool) -> Self {
        self.inner.style.expanded = Some(value);
        self
    }
    /// Set the accessible state of a composed checkbox or switch.
    pub fn checked(mut self, value: bool) -> Self {
        self.inner.style.checked = value;
        self
    }
    pub fn selected(mut self, value: bool) -> Self {
        self.inner.style.selected = Some(value);
        self
    }
    pub fn gap(mut self, value: impl Into<crate::Length>) -> Self {
        self.inner.style.set_spacing("gap", value.into());
        self
    }
    pub fn align(mut self, value: Align) -> Self {
        self.inner.style.align = Some(value);
        self
    }
    pub fn justify(mut self, value: Justify) -> Self {
        self.inner.style.justify = Some(value);
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.inner.style.disabled |= value;
        self
    }
    /// Attach a native menu to an unstyled button with the supplied content.
    /// The items are built on activation. Read the chosen command on a later frame.
    pub fn native_menu(
        mut self,
        build: impl FnOnce(&mut UiContext<'_>),
        items: impl FnOnce() -> Vec<crate::ContextMenuItem>,
    ) -> Option<crate::ContextMenuSelection> {
        let name = std::mem::take(&mut self.inner.text);
        self.inner.native_menu(&name, self.styled, build, items)
    }

    pub fn children<R>(mut self, build: impl FnOnce(&mut UiContext<'_>) -> R) -> InnerResponse<R> {
        let name = std::mem::take(&mut self.inner.text);
        self.inner.children(&name, self.styled, build)
    }
}

/// Custom WGSL surface; the builder and callback never enter the renderer.
pub struct Shader<'u, 'e, 't> {
    inner: Leaf<'u, 'e, 't>,
    params: crate::ShaderParams,
}
common!(Shader);
impl<'e> UiContext<'e> {
    pub(crate) fn shader<'u>(&'u mut self, asset: &crate::ShaderAsset) -> Shader<'u, 'e, 'static> {
        let mut inner = self.leaf(Kind::Shader, Cow::Borrowed(asset.source()));
        inner.style.width = Some(320.);
        inner.style.height = Some(180.);
        inner.style.radius = 8.;
        inner.style.clip = true;
        Shader {
            inner,
            params: crate::ShaderParams {
                source_path: asset.source_path().map(str::to_owned),
                module: asset.is_module(),
                reads_backdrop: asset.reads_backdrop(),
                prefilter_backdrop: asset.backdrop_prefiltered(),
                builtin: asset.builtin_kind(),
                ..Default::default()
            },
        }
    }
    /// Portable host replay entry point; authored code normally uses shader().
    pub fn shader_element(
        &mut self,
        key: Key,
        style: Style,
        source: &str,
        params: &crate::ShaderParams,
    ) {
        if !params.valid() {
            self.engine.error.get_or_insert(FrameError::InvalidStyle);
        }
        let identity = Identity {
            parent: self.parent,
            key,
            scope: self.scope,
        };
        let mut style = style;
        if let Some(entity) = self.engine.lookup_shader(identity) {
            style.shader_revision = entity;
        }
        let entity = self.engine.declare(
            self.parent,
            key,
            self.scope,
            Kind::Shader,
            style,
            Cow::Borrowed(source),
        );
        let node = self.engine.nodes.get_mut(entity).unwrap();
        if node.shader.as_ref() != Some(params) {
            node.shader = Some(params.clone());
            node.style.shader_revision = node.style.shader_revision.wrapping_add(1);
            node.pending_changes |= Changes::PAINT;
        }
    }
}
impl crate::ImplicitKey for Shader<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
impl Shader<'_, '_, '_> {
    /// Interpolate one scalar on target changes, using the injected native clock.
    pub fn transition_value(mut self, index: usize, milliseconds: u16) -> Self {
        let value = crate::ShaderTransition {
            index,
            milliseconds,
        };
        if let Some(existing) = self
            .params
            .transitions
            .iter_mut()
            .find(|t| t.index == index)
        {
            *existing = value;
        } else {
            self.params.transitions.push(value);
        }
        self
    }
    /// Expand only the painted canvas. Parent clips still apply.
    pub fn paint_outset(mut self, x: f32, y: f32) -> Self {
        self.params.paint_outset = [x, y];
        self
    }
    /// Build backdrop prefilter levels up to this logical-pixel sigma.
    /// The asset must declare backdrop reading; layout and hit testing are unchanged.
    pub fn prefilter_backdrop(mut self, max_sigma: f32) -> Self {
        self.params.prefilter_backdrop = Some(max_sigma);
        self
    }
    pub fn values(mut self, values: &[f32]) -> Self {
        self.params.values.clear();
        self.params.values.extend_from_slice(values);
        self
    }
    /// Set a complete WGSL module's top-level f32/vec2/vec3/vec4 uniform field.
    /// The host checks WGSL types/offsets; repeated names replace earlier values.
    /// Reserved width/height/time fields cannot be written. Do not mix with values().
    pub fn param(mut self, name: &str, value: impl Into<crate::ShaderValue>) -> Self {
        let value = value.into();
        if let Some((_, existing)) = self
            .params
            .parameters
            .iter_mut()
            .find(|(key, _)| key == name)
        {
            *existing = value;
        } else {
            self.params.parameters.push((name.to_owned(), value));
        }
        self
    }
    pub fn time(mut self, time: f32) -> Self {
        self.params.time = time;
        self
    }
    pub fn speed(mut self, speed: f32) -> Self {
        self.params.speed = speed;
        self
    }
    pub fn animated(mut self, animated: bool) -> Self {
        self.params.animated = animated;
        self
    }
    /// Synchronize the animation to the host's injected clock. A positive
    /// period wraps the shader time so precision stays stable over long runs.
    /// Paused and reduced-motion instances display the authored `time`.
    /// Zero uses elapsed time local to this visible surface.
    pub fn clock_period_ms(mut self, milliseconds: u32) -> Self {
        self.params.clock_period_ms = milliseconds;
        self
    }

    /// Animate at a discrete interval. Zero uses the display cadence.
    pub fn frame_interval_ms(mut self, milliseconds: u32) -> Self {
        self.params.frame_interval_ms = milliseconds;
        self
    }
    pub fn paused(mut self, paused: bool) -> Self {
        self.params.paused = paused;
        self
    }
}
impl Drop for Shader<'_, '_, '_> {
    fn drop(&mut self) {
        if let Some(ui) = self.inner.ui.take() {
            ui.shader_element(
                self.inner.key,
                self.inner.style,
                &self.inner.text,
                &self.params,
            );
        }
    }
}

impl UiContext<'_> {
    /// Declare a composed scalar editor. The container owns one numeric value,
    /// keyboard focus, arrow/Home/End handling and slider accessibility; its
    /// children provide all visuals and pointer targets.
    pub fn value_control<R>(
        &mut self,
        label: &str,
        value: &mut f64,
        range: std::ops::RangeInclusive<f64>,
        build: impl FnOnce(&mut UiContext<'_>, &mut f64) -> R,
    ) -> crate::ValueControlResponse<R> {
        self.value_control_with(
            label,
            value,
            range,
            1.,
            crate::WidgetRole::Slider,
            crate::FlexDirection::Row,
            |style| style,
            build,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn value_control_with<R>(
        &mut self,
        label: &str,
        value: &mut f64,
        range: std::ops::RangeInclusive<f64>,
        step: f64,
        role: crate::WidgetRole,
        direction: crate::FlexDirection,
        configure: impl FnOnce(Style) -> Style,
        build: impl FnOnce(&mut UiContext<'_>, &mut f64) -> R,
    ) -> crate::ValueControlResponse<R> {
        let key = self.engine.auto_key(self.parent);
        let mut style = self.inherited_style();
        style.control_chrome = false;
        style.role = Some(role);
        style.layout.flex_direction = Some(direction);
        style.align = Some(crate::Align::Center);
        style = configure(style);
        let mut numeric = crate::NumericRange {
            min: *range.start(),
            max: *range.end(),
            value: *value,
            high: None,
            step,
            vertical: false,
            reversed: false,
        };
        if !numeric.valid() {
            self.engine.error.get_or_insert(FrameError::InvalidStyle);
        } else if role == crate::WidgetRole::SpinButton {
            numeric.value = numeric.value.clamp(numeric.min, numeric.max);
        } else {
            numeric.value = numeric.normalize(numeric.value);
        }
        let identity = Identity {
            parent: self.parent,
            key,
            scope: self.scope,
        };
        if let Some(revision) = self.engine.lookup_numeric(identity) {
            style.numeric_revision = revision;
        }
        let entity = self.engine.declare(
            self.parent,
            key,
            self.scope,
            Kind::ValueControl,
            style,
            Cow::Borrowed(label),
        );
        let input = (!style.disabled)
            .then(|| self.engine.value(entity))
            .flatten();
        if let Some(input) = input
            && numeric.valid()
        {
            numeric.value = if role == crate::WidgetRole::SpinButton {
                numeric.normalize_stepper(input)
            } else {
                numeric.normalize(input)
            };
        }
        self.engine.set_grid(entity, None);
        let before = *value;
        *value = numeric.value;
        let focused = self.engine.focused() == Some(entity);
        let inner = self.with_parent(entity, style, false, |cx| build(cx, value));
        numeric.value = *value;
        let node = self.engine.nodes.get_mut(entity).unwrap();
        if node.numeric != Some(numeric) {
            node.numeric = Some(numeric);
            node.style.numeric_revision = node.style.numeric_revision.wrapping_add(1);
            node.pending_changes |= Changes::PAINT | Changes::SEMANTICS;
        }
        if before != *value {
            self.request_rebuild();
        }
        crate::ValueControlResponse::new(inner, input.is_some(), before != *value, *value, focused)
    }
}

/// Controlled numeric input; configuration is applied before consuming input.
pub struct Slider<'u, 'e, 't> {
    inner: Leaf<'u, 'e, 't>,
    value: &'t mut f64,
    high: Option<&'t mut f64>,
    range: crate::NumericRange,
}
common!(Slider);
impl<'e> UiContext<'e> {
    pub(crate) fn slider<'u, 't>(
        &'u mut self,
        label: impl Into<Cow<'t, str>>,
        value: &'t mut f64,
        range: std::ops::RangeInclusive<f64>,
    ) -> Slider<'u, 'e, 't> {
        let metrics = self.theme().metrics;
        let height = metrics.control_height as f32;
        let mut slider = self.slider_base(label, value, range);
        let style = &mut slider.inner.style;
        style.control_chrome = true;
        style.layout.slider_content_box = false;
        style.width = Some(240.);
        style.height = Some(height);
        style.min_height = Some(height);
        style.radius = metrics.radius as f32;
        style.transition_ms = Motion::Quick.duration_ms();
        slider
    }

    pub(crate) fn slider_base<'u, 't>(
        &'u mut self,
        label: impl Into<Cow<'t, str>>,
        value: &'t mut f64,
        range: std::ops::RangeInclusive<f64>,
    ) -> Slider<'u, 'e, 't> {
        let direction = self.inherited.layout.direction;
        let mut inner = self.leaf(Kind::Slider, label.into());
        inner.style.control_chrome = false;
        inner.style.layout.slider_content_box = true;
        inner.style.layout.direction = direction;
        let range = crate::NumericRange {
            min: *range.start(),
            max: *range.end(),
            value: *value,
            high: None,
            step: 0.,
            vertical: false,
            reversed: false,
        };
        Slider {
            inner,
            value,
            high: None,
            range,
        }
    }
    pub(crate) fn range_slider<'u, 't>(
        &'u mut self,
        label: impl Into<Cow<'t, str>>,
        low: &'t mut f64,
        high: &'t mut f64,
        range: std::ops::RangeInclusive<f64>,
    ) -> Slider<'u, 'e, 't> {
        let mut slider = self.slider(label, low, range);
        slider.range.high = Some(*high);
        slider.high = Some(high);
        slider
    }
    /// Numeric-event replay entry point for a portable declaration.
    pub fn slider_element(
        &mut self,
        key: Key,
        style: Style,
        label: &str,
        range: &mut crate::NumericRange,
    ) -> Option<f64> {
        self.declare_slider(key, style, label, range).1
    }

    fn declare_slider(
        &mut self,
        key: Key,
        mut style: Style,
        label: &str,
        range: &mut crate::NumericRange,
    ) -> (Entity, Option<f64>) {
        style.disabled |= self.inherited.disabled;
        if !range.valid() {
            self.engine.error.get_or_insert(FrameError::InvalidStyle);
        } else {
            let snapshot = *range;
            range.value = snapshot.snap_to_grid(snapshot.value);
            range.high = snapshot.high.map(|high| snapshot.snap_to_grid(high));
        }
        let identity = Identity {
            parent: self.parent,
            key,
            scope: self.scope,
        };
        if let Some(revision) = self.engine.lookup_numeric(identity) {
            style.numeric_revision = revision;
        }
        let entity = self.engine.declare(
            self.parent,
            key,
            self.scope,
            Kind::Slider,
            style,
            Cow::Borrowed(label),
        );
        let input = if style.disabled {
            None
        } else {
            self.engine.value(entity)
        };
        let high_input = if style.disabled {
            None
        } else {
            self.engine.high_value(entity)
        };
        if let Some(value) = input
            && range.valid()
        {
            range.value = range.snap_to_grid(value);
        }
        if let Some(high) = high_input
            && range.valid()
        {
            let high = range.snap_to_grid(high).max(range.value);
            range.value = range.value.min(high);
            range.high = Some(high);
        }
        let node = self.engine.nodes.get_mut(entity).unwrap();
        if node.numeric != Some(*range) {
            node.numeric = Some(*range);
            node.style.numeric_revision = node.style.numeric_revision.wrapping_add(1);
            node.pending_changes |= Changes::PAINT | Changes::SEMANTICS;
        }
        self.engine.set_grid(entity, None);
        (entity, input.map(|_| range.value))
    }

    /// Declare a visual range-slider group with two real focus/semantic
    /// children. Numeric edits are queued on the group; the children identify
    /// which bound receives keyboard, pointer, and accessibility actions.
    fn range_slider_element(
        &mut self,
        key: Key,
        mut style: Style,
        label: &str,
        range: &mut crate::NumericRange,
    ) -> (Entity, Option<f64>) {
        style.disabled |= self.inherited.disabled;
        style.role = Some(crate::WidgetRole::Group);
        style.tab_stop = false;
        if !range.valid() || range.high.is_none() {
            self.engine.error.get_or_insert(FrameError::InvalidStyle);
        } else {
            let snapshot = *range;
            range.value = snapshot.snap_to_grid(snapshot.value);
            range.high = snapshot.high.map(|high| snapshot.snap_to_grid(high));
        }
        let identity = Identity {
            parent: self.parent,
            key,
            scope: self.scope,
        };
        if let Some(revision) = self.engine.lookup_numeric(identity) {
            style.numeric_revision = revision;
        }
        let entity = self.engine.declare(
            self.parent,
            key,
            self.scope,
            Kind::ValueControl,
            style,
            Cow::Borrowed(label),
        );
        let input = (!style.disabled)
            .then(|| self.engine.value(entity))
            .flatten();
        let high_input = (!style.disabled)
            .then(|| self.engine.high_value(entity))
            .flatten();
        if let Some(value) = input
            && range.valid()
        {
            let high = high_input.or(range.high).unwrap_or(range.max);
            range.value = range.snap_to_grid(value).min(high);
        }
        if let Some(high) = high_input
            && range.valid()
        {
            range.high = Some(range.snap_to_grid(high).max(range.value));
        }
        let node = self.engine.nodes.get_mut(entity).unwrap();
        if node.numeric != Some(*range) {
            node.numeric = Some(*range);
            node.style.numeric_revision = node.style.numeric_revision.wrapping_add(1);
            node.pending_changes |= Changes::PAINT | Changes::SEMANTICS;
        }
        self.engine.set_grid(entity, None);

        let low = range.value;
        let high = range.high.unwrap_or(low);
        let min = range.min;
        let max = range.max;
        let step = range.step;
        let thumbs = self.with_parent(entity, style, false, |cx| {
            [
                (
                    Key::Static("__range_minimum"),
                    crate::SliderThumb::Minimum,
                    "minimum",
                    low,
                ),
                (
                    Key::Static("__range_maximum"),
                    crate::SliderThumb::Maximum,
                    "maximum",
                    high,
                ),
            ]
            .map(|(key, thumb, suffix, value)| {
                let mut thumb_style = cx.inherited_style();
                thumb_style.role = Some(crate::WidgetRole::Slider);
                thumb_style.control_chrome = false;
                thumb_style.slider_thumb = Some(thumb);
                thumb_style.absolute = Some([0., 0.]);
                thumb_style.width_percent = Some(100.);
                thumb_style.height_percent = Some(100.);
                let thumb_identity = Identity {
                    parent: entity,
                    key,
                    scope: cx.scope,
                };
                if let Some(revision) = cx.engine.lookup_numeric(thumb_identity) {
                    thumb_style.numeric_revision = revision;
                }
                let name = format!("{label} {suffix}");
                let thumb_entity = cx.engine.declare(
                    entity,
                    key,
                    cx.scope,
                    Kind::ValueControl,
                    thumb_style,
                    Cow::Owned(name),
                );
                let numeric = crate::NumericRange {
                    min,
                    max,
                    value,
                    high: None,
                    step,
                    vertical: range.vertical,
                    reversed: range.reversed,
                };
                let thumb_node = cx.engine.nodes.get_mut(thumb_entity).unwrap();
                if thumb_node.numeric != Some(numeric) {
                    thumb_node.numeric = Some(numeric);
                    thumb_node.style.numeric_revision =
                        thumb_node.style.numeric_revision.wrapping_add(1);
                    thumb_node.pending_changes |= Changes::PAINT | Changes::SEMANTICS;
                }
                cx.engine.set_grid(thumb_entity, None);
                thumb_entity
            })
        });
        self.engine.range_thumbs.insert(entity, thumbs);
        (entity, input.map(|_| range.value))
    }
}
impl crate::ImplicitKey for Slider<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.inner.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.inner.key = key;
        self
    }
}
impl Slider<'_, '_, '_> {
    pub(crate) fn with_step_geometry(mut self, metrics: crate::Metrics) -> Self {
        let height = metrics.space(if self.range.tick_count() > 0 { 7 } else { 5 });
        self.inner.style.width = None;
        self.min_width(metrics.space(20))
            .height(height)
            .min_height(height)
    }

    /// Keep native slider input, keyboard handling and semantics while a
    /// composed parent supplies the track and thumb visuals.
    pub fn unstyled(mut self) -> Self {
        self.inner.style.control_chrome = false;
        self.inner.style.background = None;
        self.inner.style.border_width = 0.;
        self
    }

    pub(crate) fn grab_width(mut self, width: f32) -> Self {
        self.inner.style.slider_grab_width = Some(width);
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.range.step = step;
        self
    }
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.range.vertical = vertical;
        if vertical && !self.inner.style.layout.slider_content_box {
            self.inner.style.width = Some(32.);
            self.inner.style.height = Some(180.);
        }
        self
    }
    pub fn reversed(mut self, reversed: bool) -> Self {
        self.range.reversed = reversed;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.inner.style.disabled |= disabled;
        self
    }
    fn finish(&mut self, ui: &mut UiContext<'_>) -> (Entity, crate::SliderResponse) {
        let before = *self.value;
        let before_high = self.range.high;
        let domain = crate::NumericRange {
            high: None,
            ..self.range
        };
        if let Some(high) = before_high
            && high.is_finite()
            && domain.valid()
        {
            // The caller can update either end independently between frames.
            // Sort the original pair before clamping or snapping either end.
            *self.value = before.min(high).clamp(self.range.min, self.range.max);
            self.range.value = *self.value;
            self.range.high = Some(before.max(high).clamp(self.range.min, self.range.max));
        }
        if self.range.valid() {
            let snapshot = self.range;
            *self.value = snapshot.snap_to_grid(*self.value);
            self.range.value = *self.value;
            self.range.high = snapshot.high.map(|high| snapshot.snap_to_grid(high));
        }
        let normalized = *self.value;
        let normalized_high = self.range.high;
        let identity = Identity {
            parent: ui.parent,
            key: self.inner.key,
            scope: ui.scope,
        };
        let normalized_binding = before != normalized || before_high != normalized_high;
        // A computed binding (e.g. a media playhead) can supply the same
        // off-grid value on every pass. Publish normalization once, and again
        // if a later pass actually changes the displayed range.
        let publish_normalization = normalized_binding
            && (!ui.engine.replaying_view_change
                || ui
                    .engine
                    .find_identity(identity)
                    .and_then(|id| ui.engine.node(id))
                    .and_then(|node| node.numeric)
                    != Some(self.range));
        let (entity, input) = if self.range.high.is_some() {
            ui.range_slider_element(
                self.inner.key,
                self.inner.style,
                &self.inner.text,
                &mut self.range,
            )
        } else {
            ui.declare_slider(
                self.inner.key,
                self.inner.style,
                &self.inner.text,
                &mut self.range,
            )
        };
        if let Some(value) = input
            && self.range.valid()
        {
            *self.value = self.range.snap_to_grid(value);
        }
        if let Some(high) = self.high.as_deref_mut()
            && let Some(current) = self.range.high
        {
            *high = current;
        }
        let changed = (input.is_some() && normalized != *self.value)
            || (normalized_high.is_some() && normalized_high != self.range.high);
        if changed || publish_normalization {
            ui.request_rebuild();
        }
        let pressed = ui.engine.pressed_identity(identity);
        (
            entity,
            crate::SliderResponse::new(changed, *self.value, self.range.high, pressed),
        )
    }

    /// Compose the slider face using the current value after queued input.
    pub fn children<R>(
        mut self,
        build: impl FnOnce(&mut UiContext<'_>, crate::SliderResponse) -> R,
    ) -> R {
        let ui = self.inner.ui.take().expect("slider context");
        let (entity, response) = self.finish(ui);
        ui.with_parent(entity, self.inner.style, true, |cx| build(cx, response))
    }

    pub fn response(mut self) -> crate::SliderResponse {
        let ui = self.inner.ui.take().expect("slider context");
        self.finish(ui).1
    }
    pub fn changed(self) -> bool {
        self.response().changed()
    }
}
impl Drop for Slider<'_, '_, '_> {
    fn drop(&mut self) {
        if let Some(ui) = self.inner.ui.take() {
            self.finish(ui);
        }
    }
}

impl<F, R> std::ops::Add<F> for Button<'_, '_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = InnerResponse<R>;
    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}

impl<F, R> std::ops::Add<F> for ButtonBase<'_, '_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = InnerResponse<R>;
    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}
