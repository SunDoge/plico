use super::*;

pub struct Layout<'u, 'e> {
    pub(super) text_input_client: Option<std::sync::Arc<dyn crate::TextInputClient>>,
    pub(super) ui: &'u mut UiContext<'e>,
    pub(super) key: Key,
    pub(super) kind: Kind,
    pub(super) style: Style,
    pub(super) grid: Option<crate::GridTemplate>,
    pub(super) semantic_label: Option<String>,
    pub(super) tooltip: Option<String>,
    pub(super) numeric: Option<crate::NumericRange>,
    pub(super) button_context: Option<ButtonContext>,
    pub(super) accordion_items: bool,
    pub(super) material: Option<crate::LiquidGlass>,
    pub(super) glass_group: bool,
    pub(super) shared_element: Option<(Key, crate::Animation)>,
    pub(super) selection_copy: Option<crate::selection::SelectionCopy>,
    pub(super) copy_source_label: Option<String>,
    pub(super) embedded_view: Option<crate::EmbeddedViewKey>,
    pub(super) scroll: Option<crate::ScrollState>,
}
impl Layout<'_, '_> {
    /// Receive pinch, rotation and double-tap events inside this layout. When
    /// enabled, capture scrolling and single-finger panning here as well.
    pub fn gesture_input(mut self, capture_scroll: bool) -> Self {
        self.style.gesture_input = Some(capture_scroll);
        self
    }

    /// Capture pointer drags in both parent layout axes.
    pub fn pointer_drag_handle(mut self) -> Self {
        self.style.tracks_pointer_drag = true;
        self.style.pointer_drag_axis = None;
        self
    }

    /// Capture drags along one axis while letting a cross-axis touch pan scroll its parent.
    pub fn pointer_drag_axis(mut self, axis: crate::SplitAxis) -> Self {
        self.style.tracks_pointer_drag = true;
        self.style.pointer_drag_axis = Some(axis);
        self
    }

    /// Use this layout's bounds to position a separate popup.
    pub fn popover_anchor(mut self, anchor: crate::PopoverAnchor) -> Self {
        self.style.anchor_id = Some(anchor.0);
        self
    }

    pub(crate) fn drawn_menu_group(mut self) -> Self {
        self.style.layout.drawn_menu_group = true;
        self.semantic_role(crate::WidgetRole::Group)
    }

    /// Attach an application-styled context menu to this layout and its children.
    pub fn context_menu_anchor(mut self, anchor: crate::PopoverAnchor) -> Self {
        self.style.layout.drawn_context_target = true;
        self.popover_anchor(anchor)
    }

    /// Associate this content box with a platform view owned by the host.
    #[doc(hidden)]
    pub fn embed_native_view(mut self, view: crate::EmbeddedViewKey) -> Self {
        self.embedded_view = Some(view);
        self.style.tab_stop = true;
        self.align_self(Align::Stretch)
    }

    pub(crate) fn collection_editor(mut self, enabled: bool) -> Self {
        self.style.collection_editor = enabled;
        self
    }

    pub(crate) fn collection_drag_rows(mut self, enabled: bool) -> Self {
        self.style.collection_drag_rows = enabled;
        self
    }

    pub(crate) fn focus_editor_on_click(mut self) -> Self {
        self.style.input_field_focus = true;
        self
    }

    pub(crate) fn sidebar_root(mut self) -> Self {
        self.kind = Kind::Collection;
        self.style.sidebar_owner = true;
        self.style.control_chrome = false;
        self.style.role = Some(crate::WidgetRole::Tree);
        self
    }

    pub(crate) fn tree_item_wrapper(mut self) -> Self {
        self.style.layout.tree_item_wrapper = true;
        self
    }

    pub(crate) fn tree_child_group(mut self) -> Self {
        self.style.layout.tree_child_group = true;
        self.semantic_role(WidgetRole::Group)
    }

    pub(crate) fn tree_depth(mut self, depth: usize) -> Self {
        self.style.tree_depth = Some(depth.min(u16::MAX as usize) as u16);
        self
    }

    pub(crate) fn outline_root(mut self) -> Self {
        self.kind = Kind::Collection;
        self.style.role = Some(crate::WidgetRole::Tree);
        self
    }

    pub(crate) fn outline_item(mut self, depth: usize, expanded: Option<bool>) -> Self {
        self.kind = Kind::CollectionItem;
        self.style.role = Some(crate::WidgetRole::TreeItem);
        self.style.tree_depth = Some(depth.min(u16::MAX as usize) as u16);
        self.style.expanded = expanded;
        self
    }
    pub(crate) fn table_row_scope(self) -> Self {
        self.flex_direction(crate::FlexDirection::Row)
            .semantic_role(crate::WidgetRole::TableRow)
    }

    /// Set the inherited font size in logical pixels.
    pub fn font_size(mut self, size: u16) -> Self {
        self.style.declare_font_size(size);
        self
    }
    /// Set the inherited font weight for this container.
    pub fn font_weight(mut self, weight: u16) -> Self {
        self.style.declare_font_weight(weight);
        self
    }

    pub(crate) fn foreground(mut self, color: Color) -> Self {
        self.style.declare_foreground(color);
        self
    }

    pub(crate) fn table_root(mut self) -> Self {
        self.kind = Kind::Collection;
        self.semantic_role(crate::WidgetRole::Table)
    }

    pub(crate) fn table_column_count(mut self, count: usize) -> Self {
        self.style.table_column_count = Some(count);
        self
    }

    pub(crate) fn table_column_index(mut self, index: usize) -> Self {
        self.style.table_column_index = Some(index);
        self
    }

    pub(crate) fn table_header_menu(mut self, enabled: bool) -> Self {
        self.style.table_header_menu = enabled;
        self
    }

    pub(crate) fn table_cell_menu(mut self, enabled: bool) -> Self {
        self.style.table_cell_menu = enabled;
        self
    }

    pub(crate) fn table_cell_select(mut self, enabled: bool, menu_keeps_selection: bool) -> Self {
        self.style.table_cell_select = enabled;
        self.style.table_menu_keeps_selection = menu_keeps_selection;
        self
    }

    pub(crate) fn table_cell_selection(mut self, selected: bool, cursor: Option<Color>) -> Self {
        self.style.selected = Some(selected);
        self.style.table_cell_cursor = cursor;
        self
    }

    pub(crate) fn table_size_probe(mut self, column: u64) -> Self {
        self.style.table_size_probe = Some(column);
        self
    }
    pub(crate) fn collection(
        mut self,
        selectable: bool,
        searchable: bool,
        multi: bool,
        reorder: bool,
    ) -> Self {
        if selectable || reorder {
            self.kind = Kind::Collection;
        }
        self.style.tab_stop = selectable;
        self.style.collection_search = searchable;
        self.style.collection_multi = multi;
        self.style.collection_reorder = reorder;
        self
    }

    pub(crate) fn collection_item(
        mut self,
        position: usize,
        size: usize,
        chosen: Option<bool>,
        cursor: bool,
        reorder: bool,
    ) -> Self {
        if chosen.is_some() || reorder {
            self.kind = Kind::CollectionItem;
        }
        self.style.collection_item = Some((position, size, cursor));
        self.style.selected = chosen;
        self
    }
    /// Attach a read-only numeric range and its accessible name to a composed
    /// container. Meter/progress visuals remain ordinary children while the
    /// semantic value stays on their shared root.
    pub(crate) fn semantic_range(
        mut self,
        role: crate::WidgetRole,
        label: &str,
        min: f64,
        max: f64,
        value: f64,
    ) -> Self {
        self.style.role = Some(role);
        self.semantic_label = Some(label.to_owned());
        let mut numeric = crate::NumericRange {
            min,
            max,
            value,
            high: None,
            step: 0.,
            vertical: false,
            reversed: false,
        };
        if numeric.valid() {
            numeric.value = numeric.normalize(value);
            self.numeric = Some(numeric);
        }
        self
    }

    pub(crate) fn popup_anchor(mut self) -> (Self, u64) {
        let anchor = self.ui.anchor_token(self.key);
        self.style.anchor_id = Some(anchor);
        (self, anchor)
    }

    pub(crate) fn previous_hovered_within(&self) -> bool {
        self.ui.engine.hovered_identity(crate::model::Identity {
            parent: self.ui.parent,
            key: self.key,
            scope: self.ui.scope,
        })
    }

    pub(crate) fn focus_group(mut self, axis: crate::FocusAxis) -> Self {
        self.style.focus_axis = Some(axis);
        self
    }
    pub(crate) fn selection_follows_focus(mut self, value: bool) -> Self {
        self.style.selection_follows_focus = value;
        self
    }
    /// Keep arrow navigation inside this subtree independent of surrounding groups.
    pub fn focus_group_boundary(mut self) -> Self {
        self.style.layout.focus_group_boundary = true;
        self
    }
    pub(crate) fn accordion_items(mut self) -> Self {
        self.accordion_items = true;
        self
    }
    pub(crate) fn button_context(mut self, context: ButtonContext) -> Self {
        self.button_context = Some(context);
        self
    }

    pub(crate) fn glass_group(mut self) -> Self {
        self.glass_group = true;
        self
    }

    /// Fill this container with a scene-backed material. Establishes a positioned
    /// container for its absolute background without overriding absolute layout.
    pub fn material(mut self, material: crate::LiquidGlass) -> Self {
        self.material = Some(material);
        self.style.background = None;
        if self.style.layout.position == crate::Position::Static {
            self.style.layout.position = crate::Position::Relative;
        }
        self
    }
    pub fn elevation(mut self, elevation: crate::Elevation) -> Self {
        elevation.apply(&mut self.style);
        self
    }

    /// Override this container's border while a descendant has native focus.
    /// Preserves the scoped identity and requires no application focus state.
    pub fn focus_within_border(mut self, width: f32, color: Color) -> Self {
        if self.ui.engine.focus_within(Identity {
            parent: self.ui.parent,
            key: self.key,
            scope: self.ui.scope,
        }) {
            self.style.border_width = width;
            self.style.border_color = color;
        }
        self
    }

    pub fn grid_columns(mut self, tracks: impl IntoIterator<Item: Into<crate::Track>>) -> Self {
        self.grid.get_or_insert_default().columns = tracks.into_iter().map(Into::into).collect();
        self
    }
    pub fn grid_rows(mut self, tracks: impl IntoIterator<Item: Into<crate::Track>>) -> Self {
        self.grid.get_or_insert_default().rows = tracks.into_iter().map(Into::into).collect();
        self
    }
    pub fn grid_auto_columns(
        mut self,
        tracks: impl IntoIterator<Item: Into<crate::Track>>,
    ) -> Self {
        self.grid.get_or_insert_default().auto_columns =
            tracks.into_iter().map(Into::into).collect();
        self
    }
    pub fn grid_auto_rows(mut self, tracks: impl IntoIterator<Item: Into<crate::Track>>) -> Self {
        self.grid.get_or_insert_default().auto_rows = tracks.into_iter().map(Into::into).collect();
        self
    }
    pub fn grid_areas(mut self, rows: impl IntoIterator<Item: Into<String>>) -> Self {
        self.grid.get_or_insert_default().areas = rows.into_iter().map(Into::into).collect();
        self
    }
    pub fn grid_area(mut self, name: impl Into<String>) -> Self {
        self.grid.get_or_insert_default().area = Some(name.into());
        self
    }
    pub fn min_height(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_dimension("min_height", value.into());
        self
    }
    pub fn display(mut self, value: crate::Display) -> Self {
        self.style.layout.display = value;
        self
    }
    pub fn flex_direction(mut self, value: crate::FlexDirection) -> Self {
        self.style.layout.flex_direction = Some(value);
        self
    }
    pub fn flex_wrap(mut self, value: crate::FlexWrap) -> Self {
        self.style.layout.flex_wrap = Some(value);
        self
    }
    pub fn box_sizing(mut self, value: crate::BoxSizing) -> Self {
        self.style.layout.box_sizing = value;
        self
    }
    pub fn direction(mut self, value: crate::Direction) -> Self {
        self.style.layout.direction = value;
        self
    }
    pub fn position(mut self, value: crate::Position) -> Self {
        self.style.layout.position = value;
        self
    }
    pub fn grid_flow(mut self, value: crate::GridFlow) -> Self {
        self.style.layout.grid_flow = value;
        self
    }
    pub fn align_self(mut self, value: crate::Align) -> Self {
        self.style.layout.align_self = Some(value);
        self
    }
    pub fn justify_self(mut self, value: crate::Align) -> Self {
        self.style.layout.justify_self = Some(value);
        self
    }
    pub fn justify_items(mut self, value: crate::Align) -> Self {
        self.style.layout.justify_items = Some(value);
        self
    }
    pub fn align_content(mut self, value: crate::Justify) -> Self {
        self.style.layout.align_content = Some(value);
        self
    }
    pub fn aspect_ratio(mut self, value: f32) -> Self {
        self.style.layout.aspect_ratio = Some(value);
        self
    }
    pub fn flex_basis(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.layout.flex_basis = value.into();
        self
    }
    pub fn flex_line_count(mut self, value: u16) -> Self {
        self.style.layout.flex_line_count = value;
        self
    }
    pub fn column_gap(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.layout.gap[0] = Some(value.into());
        self
    }
    pub fn row_gap(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.layout.gap[1] = Some(value.into());
        self
    }
    pub fn margin(mut self, value: impl Into<crate::Length>) -> Self {
        self.style
            .set_edges("margin", crate::Edges::all(value.into()));
        self
    }
    pub fn margin_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
        self.style.set_edges("margin", value);
        self
    }
    pub fn margin_left(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("margin", "left", value.into());
        self
    }
    pub fn margin_right(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("margin", "right", value.into());
        self
    }
    pub fn margin_top(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("margin", "top", value.into());
        self
    }
    pub fn margin_bottom(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("margin", "bottom", value.into());
        self
    }
    pub fn padding_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
        self.style.set_edges("padding", value);
        self
    }
    pub fn padding_left(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("padding", "left", value.into());
        self
    }
    pub fn padding_right(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("padding", "right", value.into());
        self
    }
    pub fn padding_top(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("padding", "top", value.into());
        self
    }
    pub fn padding_bottom(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("padding", "bottom", value.into());
        self
    }
    pub fn inset(mut self, value: impl Into<crate::Length>) -> Self {
        self.style
            .set_edges("inset", crate::Edges::all(value.into()));
        self
    }
    pub fn inset_edges(mut self, value: crate::Edges<crate::Length>) -> Self {
        self.style.set_edges("inset", value);
        self
    }
    pub fn inset_left(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("inset", "left", value.into());
        self
    }
    pub fn inset_right(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("inset", "right", value.into());
        self
    }
    pub fn inset_top(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("inset", "top", value.into());
        self
    }
    pub fn inset_bottom(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_edge("inset", "bottom", value.into());
        self
    }
    pub fn grid_row(mut self, start: crate::GridLine, end: crate::GridLine) -> Self {
        self.style.layout.grid_row = [start, end];
        self
    }
    pub fn row_span(self, count: u16) -> Self {
        self.grid_row(crate::GridLine::Auto, crate::GridLine::Span(count))
    }
    pub fn grid_column(mut self, start: crate::GridLine, end: crate::GridLine) -> Self {
        self.style.layout.grid_column = [start, end];
        self
    }
    pub fn column_span(self, count: u16) -> Self {
        self.grid_column(crate::GridLine::Auto, crate::GridLine::Span(count))
    }
    /// Move the rendered subtree relative to its layout position. Fractional
    /// offsets retain the resting text raster phase. Use layout positioning
    /// when the offset should define a new resting position.
    pub fn translate(mut self, x: f32, y: f32) -> Self {
        self.style.translate = [x, y];
        self
    }

    pub fn scale(mut self, x: f32, y: f32) -> Self {
        self.style.scale = [x, y];
        self
    }
    /// Match this container across parents by a stable key in this window.
    /// Declare one visible owner per key. On replacement, the host moves the
    /// incoming subtree from the previous owner's presented bounds.
    pub fn shared_element(mut self, key: impl Into<Key>, animation: crate::Animation) -> Self {
        animation.validate();
        self.shared_element = Some((key.into(), animation));
        self
    }

    /// Lay out a shared element at its resting origin and present it at a
    /// sampled rectangle. Installs the absolute placement, size, translation
    /// and scale; use this on the outer wrapper of the moving subtree.
    pub fn pinned_rect(self, pose: crate::PinnedRect) -> Self {
        let [width, height] = pose.layout_size();
        self.absolute(pose.origin[0], pose.origin[1])
            .width(width)
            .height(height)
            .translate(pose.translation[0], pose.translation[1])
            .scale(pose.scale(), pose.scale())
    }

    /// Place this container relative to its containing block, outside flex flow.
    pub fn absolute(mut self, left: f32, top: f32) -> Self {
        self.style.absolute = Some([left, top]);
        self.style.layout.position = crate::Position::Absolute;
        if self.style.layout.inset.is_some() {
            self.style
                .set_edge("inset", "left", crate::Length::Px(left));
            self.style.set_edge("inset", "top", crate::Length::Px(top));
        }
        self
    }
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = key.into();
        self
    }
    pub fn gap(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_spacing("gap", value.into());
        self
    }
    /// Inherit this generic family in descendant text and controls.
    pub fn font_family(mut self, family: crate::FontFamily) -> Self {
        self.style.declare_font_family(family);
        self
    }
    pub fn padding(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_spacing("padding", value.into());
        self
    }
    pub fn padding_x(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_spacing("padding_x", value.into());
        self
    }
    pub fn padding_y(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_spacing("padding_y", value.into());
        self
    }
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.style.border_width = width;
        self.style.border_edges = None;
        self.style.border_color = color;
        self
    }
    /// Set explicit per-side border widths `[top, right, bottom, left]`.
    pub fn border_edges(mut self, edges: [f32; 4], color: Color) -> Self {
        self.style.border_edges = Some(edges);
        self.style.border_color = color;
        self
    }
    pub fn border_top(mut self, width: f32, color: Color) -> Self {
        let mut edges = self
            .style
            .border_edges
            .unwrap_or([self.style.border_width; 4]);
        edges[0] = width;
        self.style.border_edges = Some(edges);
        self.style.border_color = color;
        self
    }
    pub fn border_right(mut self, width: f32, color: Color) -> Self {
        let mut edges = self
            .style
            .border_edges
            .unwrap_or([self.style.border_width; 4]);
        edges[1] = width;
        self.style.border_edges = Some(edges);
        self.style.border_color = color;
        self
    }
    pub fn border_bottom(mut self, width: f32, color: Color) -> Self {
        let mut edges = self
            .style
            .border_edges
            .unwrap_or([self.style.border_width; 4]);
        edges[2] = width;
        self.style.border_edges = Some(edges);
        self.style.border_color = color;
        self
    }
    pub fn border_left(mut self, width: f32, color: Color) -> Self {
        let mut edges = self
            .style
            .border_edges
            .unwrap_or([self.style.border_width; 4]);
        edges[3] = width;
        self.style.border_edges = Some(edges);
        self.style.border_color = color;
        self
    }
    /// Paint a two-stop linear gradient background (`angle_deg`: 0 up, 90 right, 180 down).
    pub fn background_gradient(mut self, angle_deg: f32, start: Color, end: Color) -> Self {
        self.style.background_gradient = Some(crate::LinearGradient::new(angle_deg, start, end));
        self
    }
    /// Set line height as a font-size multiplier (e.g. `1.4`).
    pub fn line_height(mut self, factor: f32) -> Self {
        self.style.line_height = Some((factor, true));
        self
    }
    /// Set an absolute line height in logical pixels.
    pub fn line_height_px(mut self, px: f32) -> Self {
        self.style.line_height = Some((px, false));
        self
    }
    /// Set extra tracking between glyphs in logical pixels.
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.style.letter_spacing = px;
        self
    }
    /// Enable OpenType tabular figures (`tnum`) for aligned numeric columns.
    pub fn tabular_nums(mut self, enabled: bool) -> Self {
        self.style.tabular_nums = enabled;
        self
    }
    pub fn width(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_dimension("width", value.into());
        self
    }
    pub fn height(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_dimension("height", value.into());
        self
    }
    pub fn width_percent(mut self, value: f32) -> Self {
        self.style
            .set_dimension("width", crate::Length::Percent(value));
        self
    }
    pub fn height_percent(mut self, value: f32) -> Self {
        self.style
            .set_dimension("height", crate::Length::Percent(value));
        self
    }
    pub fn min_width(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_dimension("min_width", value.into());
        self
    }
    pub fn max_height(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_dimension("max_height", value.into());
        self
    }
    pub fn max_width(mut self, value: impl Into<crate::Length>) -> Self {
        self.style.set_dimension("max_width", value.into());
        self
    }
    pub fn grow(mut self, value: f32) -> Self {
        self.style.grow = value;
        self
    }
    pub fn shrink(mut self, value: f32) -> Self {
        self.style.shrink = value;
        self
    }
    /// Allow read-only text in this container to be selected.
    pub fn selectable(mut self, value: bool) -> Self {
        self.style.selectable = value;
        if !value {
            self.selection_copy = None;
        }
        self
    }
    /// Provide rich clipboard content for this container's read-only selection.
    /// Return `None` to use the default plain-text copy behavior.
    pub fn copy_selection(
        mut self,
        copy: impl Fn(
            &[crate::SelectedText<'_>],
            crate::SelectionCopyMode,
        ) -> Option<crate::ClipboardContent>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.style.selectable = true;
        self.selection_copy = Some(std::sync::Arc::new(copy));
        self
    }

    /// Add a localized source-copy command to this selectable container's context menu.
    /// Use with `copy_selection` to handle `SelectionCopyMode::Source`.
    pub fn copy_source_menu_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.copy_source_label = (!label.is_empty()).then_some(label);
        self
    }

    pub fn scroll_x(mut self, value: bool) -> Self {
        self.style.scroll_x = value;
        self
    }
    pub fn scroll_y(mut self, value: bool) -> Self {
        self.style.scroll_y = value;
        self
    }
    /// Read and control the offset of this layout's enabled scrolling axes.
    pub fn track_scroll(mut self, state: &crate::ScrollState) -> Self {
        self.scroll = Some(state.clone());
        self
    }
    /// Rest at positions marked by descendants in this scrollport.
    pub fn scroll_snap(mut self, snap: crate::Snap) -> Self {
        self.style.layout.scroll_snap = snap;
        self
    }
    /// Mark this layout as a snap target on both scrolling axes.
    pub fn snap_align(mut self, align: crate::Align) -> Self {
        self.style.layout.snap_alignment = [Some(align); 2];
        self
    }
    /// Mark this layout as a horizontal snap target.
    pub fn snap_align_x(mut self, align: crate::Align) -> Self {
        self.style.layout.snap_alignment[0] = Some(align);
        self
    }
    /// Mark this layout as a vertical snap target.
    pub fn snap_align_y(mut self, align: crate::Align) -> Self {
        self.style.layout.snap_alignment[1] = Some(align);
        self
    }
    /// Enable touch-driven rubber-band motion at the edges of this viewport.
    pub fn scroll_overscroll(mut self, value: bool) -> Self {
        self.style.scroll_overscroll = value;
        self
    }
    /// Enable pull-to-refresh and show its active state. The container's
    /// response reports a click once when the gesture requests a refresh.
    pub fn pull_to_refresh(mut self, refreshing: bool) -> Self {
        self.style.scroll_y = true;
        self.style.pull_refresh = Some(refreshing);
        self
    }
    pub fn clip(mut self, value: bool) -> Self {
        self.style.clip = value;
        self
    }
    pub fn wrap(mut self, value: bool) -> Self {
        self.style.wrap = value;
        self
    }
    pub fn align(mut self, value: Align) -> Self {
        self.style.align = Some(value);
        self
    }
    pub fn justify(mut self, value: Justify) -> Self {
        self.style.justify = Some(value);
        self
    }
    /// An outer box shadow, excluded from the container interior.
    pub fn shadow(mut self, shadow: crate::BoxShadow) -> Self {
        self.style.shadow = Some(shadow);
        self
    }
    /// Add a broad ambient shadow beneath the primary contact shadow.
    pub fn ambient_shadow(mut self, shadow: crate::BoxShadow) -> Self {
        self.style.ambient_shadow = Some(shadow);
        self
    }
    /// Add an inner shadow clipped to the container contour.
    pub fn inset_shadow(mut self, shadow: crate::BoxShadow) -> Self {
        self.style.inset_shadow = Some(shadow);
        self
    }
    /// Clear contact, ambient and inset shadows.
    pub fn no_shadow(mut self) -> Self {
        self.style.shadow = None;
        self.style.ambient_shadow = None;
        self.style.inset_shadow = None;
        self
    }
    /// Blur this container and its content, in logical Gaussian sigma units.
    pub fn blur(mut self, sigma: f32) -> Self {
        self.style.foreground_blur = sigma;
        self
    }
    /// Blur the already-painted application backdrop behind this container.
    pub fn backdrop_blur(mut self, sigma: f32) -> Self {
        self.style.backdrop_blur = sigma;
        self
    }
    /// Keep this container at least `top` logical pixels below the top of its
    /// nearest scrollable ancestor while its containing block is visible.
    /// This is CSS `position: sticky` for the top edge; the node still
    /// participates in normal flow.
    pub fn sticky(mut self, top: f32) -> Self {
        self.style.sticky_top = Some(top.max(0.));
        self.style.sticky_percent.top = false;
        self
    }
    /// Set the top inset as a percentage of the nearest vertical scrollport.
    pub fn sticky_percent(mut self, percent: f32) -> Self {
        self.style.sticky_top = Some(percent.max(0.));
        self.style.sticky_percent.top = true;
        self
    }
    /// Pin the bottom edge within the vertical scrollport and parent content box.
    /// When both vertical insets cannot fit, the top constraint takes precedence.
    pub fn sticky_bottom(mut self, inset: f32) -> Self {
        self.style.sticky_bottom = Some(inset.max(0.));
        self.style.sticky_percent.bottom = false;
        self
    }
    /// Set the bottom inset as a percentage of the nearest vertical scrollport.
    pub fn sticky_bottom_percent(mut self, percent: f32) -> Self {
        self.style.sticky_bottom = Some(percent.max(0.));
        self.style.sticky_percent.bottom = true;
        self
    }
    /// Hold this node at the leading edge of its horizontal scrollport,
    /// inset by the specified distance, over its scrolling siblings.
    pub fn sticky_inline_start(mut self, inset: f32) -> Self {
        self.style.sticky_inline_start = Some(inset.max(0.));
        self.style.sticky_percent.inline_start = false;
        self
    }
    /// Set the inline start inset as a percentage of the nearest horizontal scrollport.
    pub fn sticky_inline_start_percent(mut self, percent: f32) -> Self {
        self.style.sticky_inline_start = Some(percent.max(0.));
        self.style.sticky_percent.inline_start = true;
        self
    }

    /// Pin to the right edge in LTR or the left edge in RTL. If both
    /// horizontal constraints cannot fit, the logical start takes precedence.
    pub fn sticky_inline_end(mut self, inset: f32) -> Self {
        self.style.sticky_inline_end = Some(inset.max(0.));
        self.style.sticky_percent.inline_end = false;
        self
    }
    /// Set the inline end inset as a percentage of the nearest horizontal scrollport.
    pub fn sticky_inline_end_percent(mut self, percent: f32) -> Self {
        self.style.sticky_inline_end = Some(percent.max(0.));
        self.style.sticky_percent.inline_end = true;
        self
    }

    /// Push this sticky node out when the next sticky sibling reaches it.
    /// Intended for section headers; ordinary sticky positioning does not
    /// enable sibling interaction.
    pub fn sticky_push(mut self, enabled: bool) -> Self {
        self.style.sticky_push = enabled;
        self
    }
    /// Tint only the background; text and child controls remain opaque.
    pub fn background_alpha(mut self, alpha: f32) -> Self {
        self.style.background_alpha = alpha;
        self
    }
    /// Tint only the border; background and child controls remain opaque.
    pub fn border_alpha(mut self, alpha: f32) -> Self {
        self.style.border_alpha = alpha;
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
    /// Request a pointer cursor over this layout without making it clickable.
    pub fn cursor(mut self, cursor: crate::CursorStyle) -> Self {
        self.style.cursor = Some(cursor);
        self
    }
    pub fn opacity(mut self, value: f32) -> Self {
        self.style.opacity = value;
        self
    }
    pub fn corner_smoothing(mut self, value: f32) -> Self {
        self.style.corner_smoothing = value;
        self
    }
    pub fn radius(mut self, px: f32) -> Self {
        self.style.radius = px;
        self.style.corner_radii = None;
        self
    }
    /// Set explicit per-corner radii `[top_left, top_right, bottom_right, bottom_left]`.
    pub fn corner_radii(mut self, radii: crate::CornerRadii) -> Self {
        self.style.corner_radii = Some(radii);
        self
    }
    pub fn radius_corners(
        mut self,
        top_left: f32,
        top_right: f32,
        bottom_right: f32,
        bottom_left: f32,
    ) -> Self {
        self.style.corner_radii = Some(crate::CornerRadii::new(
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        ));
        self
    }
    pub fn radius_top(mut self, px: f32) -> Self {
        self.style.corner_radii = Some(crate::CornerRadii::top(px));
        self
    }
    pub fn radius_bottom(mut self, px: f32) -> Self {
        self.style.corner_radii = Some(crate::CornerRadii::bottom(px));
        self
    }
    pub fn radius_left(mut self, px: f32) -> Self {
        self.style.corner_radii = Some(crate::CornerRadii::left(px));
        self
    }
    pub fn radius_right(mut self, px: f32) -> Self {
        self.style.corner_radii = Some(crate::CornerRadii::right(px));
        self
    }
    pub fn motion(self, preset: Motion) -> Self {
        self.transition(preset.duration_ms())
    }
    /// Mount at this presentation, then animate to the authored target using
    /// the host's motion clock. Descendants share the group's transform.
    pub fn enter_from(mut self, presentation: crate::Presentation) -> Self {
        self.style.enter_from = Some(presentation);
        self
    }

    pub fn transition(mut self, milliseconds: u16) -> Self {
        self.style.transition_ms = milliseconds;
        self
    }
    pub fn background(mut self, color: Color) -> Self {
        self.style.background = Some(color);
        self
    }
    pub fn disabled(mut self, value: bool) -> Self {
        self.style.disabled |= value;
        self
    }
    /// Handle clicks on this container and its passive content. Nested controls
    /// keep their own interaction and focus. Read the children response's clicked().
    pub fn clickable(mut self, label: &str) -> Self {
        if self.ui.in_button {
            self.ui
                .engine
                .error
                .get_or_insert(crate::FrameError::NestedControl);
        }
        self.style.clickable_layout = true;
        self.style.layout.focus_target = true;
        self.style.tab_stop = true;
        self.aria_label(label)
    }

    /// Make a custom input surface a keyboard focus target in Tab order.
    pub fn focusable(mut self) -> Self {
        self.style.layout.focus_target = true;
        self.style.tab_stop = true;
        self
    }

    /// Allow focus to land on this container without adding a Tab stop.
    /// Tab from the boundary goes to its first focusable child.
    pub fn focus_target(mut self) -> Self {
        self.style.layout.focus_target = true;
        self.style.tab_stop = false;
        self
    }

    /// Attach native text input to this layout and make it a single Tab stop.
    pub fn text_input_client(
        mut self,
        label: &str,
        client: std::sync::Arc<dyn crate::TextInputClient>,
    ) -> Self {
        self.text_input_client = Some(client);
        self.style.layout.focus_target = true;
        self.style.tab_stop = true;
        self.aria_label(label)
    }

    /// Expose a semantic role for a composed widget. Interactive roles belong
    /// on the control that handles the input.
    pub(crate) fn semantic_role(mut self, role: crate::WidgetRole) -> Self {
        self.style.role = Some(role);
        self
    }
    pub(crate) fn semantic_label(mut self, label: impl Into<String>) -> Self {
        self.semantic_label = Some(label.into());
        self
    }

    /// Present an inline, assertive announcement without taking keyboard focus.
    pub fn aria_alert(self, message: impl Into<String>) -> Self {
        self.semantic_role(crate::WidgetRole::Alert)
            .semantic_label(message)
    }

    /// Identify a named log whose children are messages in chronological order.
    pub fn aria_log(self, label: impl Into<String>) -> Self {
        self.semantic_role(crate::WidgetRole::Log)
            .semantic_label(label)
    }

    /// Identify the container of a read-only list.
    pub fn aria_list(self) -> Self {
        self.semantic_role(crate::WidgetRole::List)
    }

    /// Identify an item within a read-only list.
    pub fn aria_list_item(self) -> Self {
        self.semantic_role(crate::WidgetRole::ListItem)
    }

    /// Expose the semantics of a read-only table or one of its parts.
    pub fn aria_table_role(self, role: crate::TableRole) -> Self {
        self.semantic_role(match role {
            crate::TableRole::Table => crate::WidgetRole::Table,
            crate::TableRole::Row => crate::WidgetRole::TableRow,
            crate::TableRole::Cell => crate::WidgetRole::TableCell,
            crate::TableRole::ColumnHeader => crate::WidgetRole::ColumnHeader,
        })
    }

    /// Declare the dimensions of a read-only table.
    pub fn aria_table_dimensions(mut self, rows: usize, columns: usize) -> Self {
        self.style.table_row_count = Some(rows);
        self.style.table_column_count = Some(columns);
        self.aria_table_role(crate::TableRole::Table)
    }

    /// Give a row or cell its zero-based row index.
    pub fn aria_table_row_index(mut self, index: usize) -> Self {
        self.style.table_row_index = Some(index);
        self
    }

    /// Give a cell or column header its zero-based column index.
    pub fn aria_table_column_index(self, index: usize) -> Self {
        self.table_column_index(index)
    }

    /// Start an accessibility row inside a read-only table with shared grid
    /// tracks. Declare this empty marker immediately before its sibling cells.
    /// It does not occupy a grid track.
    pub fn aria_grid_row(mut self, index: usize) -> Self {
        self.style.table_grid_row = true;
        self.aria_table_role(crate::TableRole::Row)
            .aria_table_row_index(index)
            .display(crate::Display::None)
    }

    /// Set the accessible name of a composed container such as a toolbar.
    pub fn aria_label(self, label: &str) -> Self {
        self.semantic_label(label)
    }

    /// Show a tooltip when the pointer rests over this container or one
    /// of its children. The tooltip does not affect the container's size.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        self.tooltip = (!text.is_empty()).then_some(text);
        self
    }

    /// Hide an implementation subtree from accessibility while retaining its
    /// visual tree. Framework page transitions and composed controls use it.
    pub(crate) fn semantic_hidden(mut self, value: bool) -> Self {
        self.style.semantic_hidden = value;
        self
    }

    /// Deliver an unhandled Escape from this focus subtree as an activation
    /// on the container response. Nested scopes dismiss innermost first.
    pub fn dismiss_on_focused_escape(mut self) -> Self {
        self.style.dismiss_on_focused_escape = true;
        self
    }

    /// Declare an empty container, such as a flex spacer or painted track.
    /// This is shorthand for `children(|_| {})` / `+ |_cx| {}`.
    pub fn end(self) -> InnerResponse<()> {
        self.children(|_| {})
    }

    /// Declare this container's children. The response carries the closure's
    /// result and reports activation for a clickable layout.
    pub fn children<R>(self, build: impl FnOnce(&mut UiContext<'_>) -> R) -> InnerResponse<R> {
        let mut build = Some(build);
        let mut result = None;
        let response = self.children_erased(&mut |cx| {
            result = Some(build.take().expect("layout children run once")(cx));
        });
        InnerResponse {
            inner: result.expect("layout children were built"),
            response,
        }
    }

    // Share container setup across closure types and downstream crates.
    #[inline(never)]
    fn children_erased(self, build: &mut dyn FnMut(&mut UiContext<'_>)) -> Response {
        let entity = self.ui.engine.declare(
            self.ui.parent,
            self.key,
            self.ui.scope,
            self.kind,
            self.style,
            Cow::Borrowed(""),
        );
        self.ui.engine.bind_scroll(entity, self.scroll);
        self.ui
            .engine
            .bind_text_input_client(entity, self.text_input_client);
        if let Some(view) = self.embedded_view {
            self.ui.engine.embedded_views.insert(entity, view);
        }
        if let Some(spec) = self.shared_element {
            self.ui.engine.shared_elements.insert(entity, spec);
        }
        if self.ui.engine.text_edit_menu_slot == Some(self.key) {
            self.ui
                .engine
                .text_edit_menu_labels
                .entry(entity)
                .or_default()
                .translate(self.ui.localizer);
        }
        if self.style.selectable {
            let copy = self.ui.tr("selection-copy", "Copy");
            let select_all = self.ui.tr("selection-select-all", "Select All");
            let labels = self
                .ui
                .engine
                .selection_menu_labels
                .entry(entity)
                .or_default();
            if labels.copy != copy {
                labels.copy = copy.into_owned();
            }
            if labels.select_all != select_all {
                labels.select_all = select_all.into_owned();
            }
            labels.copy_source = self.selection_copy.as_ref().and(self.copy_source_label);
            if let Some(copy) = self.selection_copy {
                self.ui.engine.selection_copy.insert(entity, copy);
            }
        }
        let node = self.ui.engine.nodes.get_mut(entity).unwrap();
        node.set_semantic_label(self.semantic_label.as_deref().unwrap_or(""));
        let tooltips = &mut self.ui.engine.tooltips;
        if tooltips.get(&entity) != self.tooltip.as_ref() {
            if let Some(tooltip) = self.tooltip {
                tooltips.insert(entity, tooltip);
            } else {
                tooltips.remove(&entity);
            }
            node.pending_changes |= Changes::SEMANTICS;
        }
        if node.numeric != self.numeric {
            node.numeric = self.numeric;
            node.style.numeric_revision = node.style.numeric_revision.wrapping_add(1);
            node.pending_changes |= Changes::SEMANTICS;
        }
        self.ui.engine.set_grid(entity, self.grid.as_ref());
        let activated = (self.style.clickable_layout
            || self.style.pull_refresh == Some(false)
            || self.style.dismiss_on_focused_escape)
            && !self.style.disabled
            && self.ui.engine.clicked(entity);
        self.ui.with_parent(entity, self.style, false, |cx| {
            if let Some(material) = self.material {
                if self.glass_group {
                    material.show_face(
                        cx,
                        self.style.radius,
                        crate::materials::GlassFace::Group(self.kind == Kind::Column),
                    );
                } else {
                    material.show(cx, self.style.radius, self.style.corner_smoothing);
                }
            }
            let previous_accordion = cx.accordion_items;
            let previous_accordion_index = cx.accordion_index;
            if self.accordion_items {
                cx.accordion_items = true;
                cx.accordion_index = 0;
            }
            let previous = cx.button_context;
            cx.button_context = self.button_context.unwrap_or(previous);
            build(cx);
            if self.style.uses_toolbar_overflow() {
                crate::widgets::toolbar_overflow(cx, self.style.layout.direction);
            }
            cx.button_context = previous;
            cx.accordion_items = previous_accordion;
            cx.accordion_index = previous_accordion_index;
        });
        Response::new(
            activated,
            !self.style.disabled,
            self.style.clickable_layout && !self.style.disabled && self.ui.engine.hovered(entity),
            self.style.clickable_layout && self.ui.engine.focused() == Some(entity),
        )
    }
}
/// Native operator spelling for the consuming children operation.
/// The closure receives the child context; its return value is preserved.
impl crate::ImplicitKey for Layout<'_, '_> {
    fn key_of(&self) -> Key {
        self.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}
impl<F, R> std::ops::Add<F> for Layout<'_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = InnerResponse<R>;

    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}
