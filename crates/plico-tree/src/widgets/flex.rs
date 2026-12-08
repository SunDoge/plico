//! Owned Flexbox container & box primitives backed by Taffy + continuous corners.

use std::hash::Hash;

use kurbo::{Affine, Stroke};
use plico_renderer::{Scene, SemanticRole, corner_shape::corner_shape, style::CornerRadii};
use taffy::{prelude::*, util::ResolveOrZero};

use crate::{
    Presentation, impl_box_style_methods,
    key::{Key, NodeId},
    style::{BoxStyle, Color, FlexDirection, Length},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, InnerResponse, LayoutCx, PaintCx, Point, Response, Size,
        Widget, WidgetSpec,
    },
};

/// Shared non-generic Taffy storage reused by containers and composed buttons.
pub(crate) struct TaffyLayout {
    taffy: TaffyTree<NodeId>,
    child_taffy_ids: Vec<(NodeId, taffy::NodeId)>,
    child_ids_buf: Vec<taffy::NodeId>,
    pub(super) baselines: [Option<f32>; 2],
}

impl Default for TaffyLayout {
    fn default() -> Self {
        Self {
            taffy: TaffyTree::new(),
            child_taffy_ids: Vec::new(),
            child_ids_buf: Vec::new(),
            baselines: [None; 2],
        }
    }
}

impl TaffyLayout {
    pub(crate) fn run(
        &mut self,
        root_style: taffy::Style,
        cx: &mut LayoutCx<'_>,
        constraints: BoxConstraints,
    ) -> Size {
        self.run_children(root_style, cx, constraints, &cx.children())
    }

    pub(super) fn run_children(
        &mut self,
        root_style: taffy::Style,
        cx: &mut LayoutCx<'_>,
        constraints: BoxConstraints,
        children: &[NodeId],
    ) -> Size {
        let Self {
            taffy,
            child_taffy_ids,
            child_ids_buf,
            baselines,
        } = self;
        *baselines = [None; 2];
        // Whole-DIP rounding can drop the last physical pixel in an export.
        if cx.tree.fractional_layout {
            taffy.disable_rounding();
        } else {
            taffy.enable_rounding();
        }
        taffy.clear();
        child_taffy_ids.clear();
        child_ids_buf.clear();
        for &child in children {
            let child_style = cx.child_taffy_style(child);
            if let Ok(tid) = taffy.new_leaf_with_context(child_style, child) {
                child_taffy_ids.push((child, tid));
                child_ids_buf.push(tid);
            }
        }
        let mut root_style = root_style;
        let mut content_insets = taffy::Size::ZERO;
        if root_style.box_sizing == taffy::BoxSizing::ContentBox {
            let parent_width = constraints
                .max
                .width
                .is_finite()
                .then_some(constraints.max.width);
            let padding = root_style.padding.resolve_or_zero(parent_width, |_, _| 0.);
            let border = root_style.border.resolve_or_zero(parent_width, |_, _| 0.);
            content_insets.width = padding.horizontal_axis_sum() + border.horizontal_axis_sum();
            content_insets.height = padding.vertical_axis_sum() + border.vertical_axis_sum();
        }
        if constraints.max.width.is_finite()
            && (constraints.max.width - constraints.min.width).abs() < 0.01
        {
            root_style.size.width =
                taffy::Dimension::length((constraints.max.width - content_insets.width).max(0.));
        }
        if constraints.max.height.is_finite()
            && (constraints.max.height - constraints.min.height).abs() < 0.01
        {
            root_style.size.height =
                taffy::Dimension::length((constraints.max.height - content_insets.height).max(0.));
        }
        let Ok(root_tid) = taffy.new_with_children(root_style, child_ids_buf) else {
            return constraints.min;
        };

        let avail = taffy::Size {
            width: if constraints.max.width.is_finite() {
                AvailableSpace::Definite(constraints.max.width)
            } else {
                AvailableSpace::MaxContent
            },
            height: if constraints.max.height.is_finite() {
                AvailableSpace::Definite(constraints.max.height)
            } else {
                AvailableSpace::MaxContent
            },
        };

        let _ =
            taffy.compute_layout_with_measure(
                root_tid,
                avail,
                |inputs, _tid, node_context, _style| {
                    let Some(&mut child_id) = node_context else {
                        return taffy::LayoutOutput::from_outer_size(taffy::Size::ZERO);
                    };
                    let max_w = inputs.known_dimensions.width.unwrap_or(
                        match inputs.available_space.width {
                            AvailableSpace::Definite(v) => v,
                            AvailableSpace::MinContent => 0.,
                            AvailableSpace::MaxContent => f32::INFINITY,
                        },
                    );
                    let max_h = inputs.known_dimensions.height.unwrap_or(
                        match inputs.available_space.height {
                            AvailableSpace::Definite(v) => v,
                            AvailableSpace::MinContent => 0.,
                            AvailableSpace::MaxContent => f32::INFINITY,
                        },
                    );
                    let min_w = inputs.known_dimensions.width.unwrap_or(0.);
                    let min_h = inputs.known_dimensions.height.unwrap_or(0.);
                    let measured = cx.measure_child_layout(
                        child_id,
                        BoxConstraints {
                            min: Size::new(min_w, min_h),
                            max: Size::new(max_w, max_h),
                        },
                    );
                    taffy::LayoutOutput {
                        baselines: taffy::Baselines {
                            first: measured.baselines[0],
                            last: measured.baselines[1],
                        },
                        ..taffy::LayoutOutput::from_outer_size(taffy::Size {
                            width: measured.size.width,
                            height: measured.size.height,
                        })
                    }
                },
            );

        for &(child_id, tid) in child_taffy_ids.iter() {
            if let Ok(layout) = taffy.layout(tid) {
                let final_size = Size::new(layout.size.width, layout.size.height);
                cx.layout_child(child_id, BoxConstraints::tight(final_size));
                cx.place_child(child_id, Point::new(layout.location.x, layout.location.y));
                let child = cx.tree.pod(child_id);
                if let Some(widget) = child.widget.as_deref()
                    && !widget.is_overlay()
                    && taffy
                        .style(tid)
                        .is_ok_and(|style| style.position != taffy::Position::Absolute)
                {
                    let [first, last] = widget.layout_baselines();
                    if let Some(first) = first {
                        baselines[0].get_or_insert(first + layout.location.y);
                    }
                    if let Some(last) = last.or(first) {
                        baselines[1] = Some(last + layout.location.y);
                    }
                }
            }
        }

        let root_size = taffy
            .layout(root_tid)
            .map(|l| Size::new(l.size.width, l.size.height))
            .unwrap_or(constraints.min);
        constraints.constrain(root_size)
    }
}

use super::panel_glass::{PanelGlass, paint_panel};

/// Retained Flexbox container widget with persistent `TaffyTree` buffer.
pub struct FlexWidget {
    direction: FlexDirection,
    style: BoxStyle,
    presentation: Presentation,
    animated_placement: bool,
    grid_cell: Option<([i16; 2], [u16; 2])>,
    grid_area: Option<Line<GridPlacement>>,
    grid_column_span: Option<u16>,
    basis: Option<f32>,
    align_self: Option<taffy::AlignSelf>,
    layout: TaffyLayout,
    glass: Option<Box<PanelGlass>>,
    semantics: Option<(SemanticRole, String)>,
    pub(crate) context_menu: Option<Box<super::context_menu::ContextTarget>>,
    track_hover: bool,
    sticky_header: Option<f32>,
    snap_align: Option<crate::Align>,
    pub(crate) toggle_group: Option<Box<super::toggle_group::GroupFocus>>,
    pub(super) underline: Option<Box<super::selection::underline::Underline>>,
}

impl FlexWidget {
    pub fn direction(&self) -> FlexDirection {
        self.direction
    }

    pub(crate) fn is_choice_group(&self) -> bool {
        self.semantics.as_ref().is_some_and(|(role, _)| {
            matches!(role, SemanticRole::RadioGroup | SemanticRole::TabList)
        })
    }

    pub(super) fn sticky_header_inset(&self) -> Option<f32> {
        self.sticky_header
            .filter(|_| self.style.position != crate::Position::Absolute)
    }

    pub(super) fn scroll_snap_align(&self) -> Option<crate::Align> {
        self.snap_align
    }

    pub fn box_style(&self) -> &BoxStyle {
        &self.style
    }
}

impl Widget for FlexWidget {
    fn animated_box_style(&mut self) -> Option<&mut BoxStyle> {
        Some(&mut self.style)
    }

    fn presentation(&self) -> Presentation {
        if self.animated_placement {
            self.presentation
        } else {
            self.presentation.with_opacity(self.style.opacity)
        }
    }

    fn layout_baselines(&self) -> [Option<f32>; 2] {
        self.layout.baselines
    }

    fn taffy_style(&self) -> taffy::Style {
        let mut style = self.style.to_taffy_flex(self.direction);
        style.align_self = self.align_self;
        if let Some(basis) = self.basis {
            style.flex_basis = length(basis);
        }
        if let Some(([column, row], [columns, rows])) = self.grid_cell {
            style.grid_column.start = line(column);
            style.grid_row.start = line(row);
            style.grid_column.end = span(columns);
            style.grid_row.end = span(rows);
        }
        if let Some(span_columns) = self.grid_column_span {
            style.grid_column.end = span(span_columns);
        }
        if let Some(area) = &self.grid_area {
            style.grid_column.clone_from(area);
            style.grid_row.clone_from(area);
        }
        style
    }

    fn focusable(&self) -> bool {
        !self.style.disabled
            && self
                .context_menu
                .as_ref()
                .is_some_and(|menu| menu.focusable)
    }

    fn interactive(&self) -> bool {
        self.track_hover && !self.style.disabled
    }

    fn hover_changed(&mut self, _: bool) -> bool {
        self.track_hover
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        self.style.cursor.filter(|_| !self.style.disabled)
    }

    fn focus_ring_outset(&self) -> f64 {
        if self.focusable() { 2. } else { 0. }
    }

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn covers_embedded_view(&self) -> bool {
        !self.style.disabled && (self.style.background.is_some() || self.style.material.is_some())
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        if !cx.has_children()
            && self.style.box_sizing == plico::BoxSizing::BorderBox
            && self.style.aspect_ratio.is_none()
        {
            self.layout.baselines = [None; 2];
            // Empty boxes still participate in manual layout (e.g. scroll spacers).
            let style = &self.style;
            let size = |preferred: Length, min, max, available, padding: f32| {
                let min = BoxStyle::resolve_axis(min, available, 0.);
                let max = BoxStyle::resolve_axis(max, available, f32::INFINITY);
                BoxStyle::resolve_axis(preferred, available, padding)
                    .max(min)
                    .min(max.max(min))
                    .max(padding)
            };
            let border = 2. * style.border_width;
            return constraints.constrain(Size::new(
                size(
                    style.width,
                    style.min_width,
                    style.max_width,
                    constraints.max.width,
                    style.padding.left + style.padding.right + border,
                ),
                size(
                    style.height,
                    style.min_height,
                    style.max_height,
                    constraints.max.height,
                    style.padding.top + style.padding.bottom + border,
                ),
            ));
        }
        let root_style = self.style.to_taffy_flex(self.direction);
        self.layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let style = BoxStyle {
            opacity: 1.,
            ..self.style
        };
        paint_panel(self.glass.as_deref(), style, cx, scene);
        cx.paint_box_children(scene, &style);
        if let Some(underline) = &self.underline {
            underline.paint(cx, scene);
        }
        if cx.focused() && self.focusable() {
            let outline = corner_shape(
                cx.rect().inflate(1., 1.),
                CornerRadii::uniform(self.style.radius + 1.),
                self.style.corner_smoothing,
            );
            let color = crate::style::resolve_color(cx.theme(), Color::Focus);
            scene.stroke(&Stroke::new(2.), Affine::IDENTITY, color, None, &outline);
        }
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        if let Some((role, label)) = &self.semantics {
            node.role = *role;
            if *role != SemanticRole::ListItem || !label.is_empty() {
                node.label = Some(label.clone());
            }
            if self.context_menu.is_some() {
                node.states.focus_target = self.focusable();
            }
        }
    }

    crate::impl_widget_any!();
}

/// Owned builder for vertical/horizontal flex containers (`column()`, `row()`).
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Flex {
    key: Option<Key>,
    direction: FlexDirection,
    style: BoxStyle,
    style_animation: Option<plico::Animation>,
    presentation: Presentation,
    animated_placement: bool,
    grid_cell: Option<([i16; 2], [u16; 2])>,
    grid_area: Option<Line<GridPlacement>>,
    grid_column_span: Option<u16>,
    basis: Option<f32>,
    align_self: Option<taffy::AlignSelf>,
    semantics: Option<(SemanticRole, String)>,
    selectable: bool,
    font_size: Option<f32>,
    text_color: Option<Color>,
    copy_provider: Option<crate::selection::CopyProvider>,
    tooltip: Option<String>,
    context_focusable: Option<bool>,
    track_hover: bool,
    sticky_header: Option<f32>,
    snap_align: Option<crate::Align>,
    toggle_group_equal: Option<bool>,
}

impl Flex {
    /// Animate compatible layout lengths, padding, gap, and surface paint.
    /// Frames are sampled by the host and run layout only when geometry changes.
    pub fn animate_style(mut self, animation: plico::Animation) -> Self {
        animation.validate();
        self.style_animation = Some(plico::Animation {
            non_motion: false,
            ..animation
        });
        self
    }

    pub(super) fn with_toggle_group(mut self, equal: bool) -> Self {
        self.toggle_group_equal = Some(equal);
        self
    }

    /// Receive hover changes in the declaration pass. The container becomes a pointer target.
    pub fn track_hover(mut self) -> Self {
        self.track_hover = true;
        self
    }

    /// Mark this container as a resting position on the enclosing scrollport's primary axis.
    pub fn snap_align(mut self, align: crate::Align) -> Self {
        self.snap_align = Some(align);
        self
    }

    /// Pin this direct scroll child at the top or left edge of its viewport.
    /// The header remains in the flow and the following header pushes it away.
    pub fn sticky_header(mut self, inset: f32) -> Self {
        self.sticky_header = inset.is_finite().then_some(inset.max(0.));
        self
    }

    pub(crate) fn with_box_style(mut self, style: BoxStyle) -> Self {
        self.style = style;
        self
    }

    impl_box_style_methods!(style);

    /// Place the container in a cell of its parent's grid. Lines start at one.
    pub fn grid_cell(self, column: i16, row: i16) -> Self {
        self.grid_cell_span(column, row, 1, 1)
    }

    /// Place a container at one-based grid coordinates with explicit track spans.
    pub fn grid_cell_span(mut self, column: i16, row: i16, columns: u16, rows: u16) -> Self {
        self.grid_area = None;
        self.grid_column_span = None;
        self.grid_cell =
            (column != 0 && row != 0).then_some(([column, row], [columns.max(1), rows.max(1)]));
        self
    }

    pub fn column_span(mut self, columns: u16) -> Self {
        self.grid_area = None;
        self.grid_column_span = Some(columns.max(1));
        self
    }

    pub fn grid_area(mut self, name: &str) -> Self {
        self.grid_cell = None;
        self.grid_column_span = None;
        self.grid_area = Some(Line {
            start: GridPlacement::NamedLine(format!("{name}-start"), 1),
            end: GridPlacement::NamedLine(format!("{name}-end"), 1),
        });
        self
    }

    pub fn reverse(mut self, reverse: bool) -> Self {
        self.direction = match (self.direction, reverse) {
            (FlexDirection::Row | FlexDirection::RowReverse, true) => FlexDirection::RowReverse,
            (FlexDirection::Row | FlexDirection::RowReverse, false) => FlexDirection::Row,
            (_, true) => FlexDirection::ColumnReverse,
            (_, false) => FlexDirection::Column,
        };
        self
    }

    /// Set the preferred size along the parent flex container's main axis.
    pub fn flex_basis(mut self, basis: f32) -> Self {
        self.basis = basis.is_finite().then_some(basis.max(0.));
        self
    }

    /// Override cross-axis alignment in the parent flex container.
    pub fn align_self(mut self, alignment: crate::Align) -> Self {
        self.align_self = Some(crate::style::taffy_alignment(alignment));
        self
    }

    /// Move the painted subtree and its input bounds by logical pixels.
    pub fn translate(mut self, x: f32, y: f32) -> Self {
        self.presentation = self.presentation.translated(x, y);
        self
    }

    /// Scale the painted subtree and its input bounds around the center.
    pub fn scale(mut self, scale: f32) -> Self {
        self.presentation = self.presentation.scaled(scale);
        self
    }

    /// Place this container at its resting layout rectangle and paint it at the
    /// sampled rectangle, preserving fractional motion relative to layout.
    pub fn pinned_rect(self, pose: plico::PinnedRect) -> Self {
        let [left, top] = pose.layout_origin();
        let [width, height] = pose.layout_size();
        let [x, y] = pose.translation();
        self.absolute(left, top)
            .size(width, height)
            .translate(x, y)
            .scale(pose.scale())
    }

    /// Set the cursor without making this container intercept clicks.
    pub fn cursor(mut self, cursor: crate::CursorStyle) -> Self {
        self.style.cursor = Some(cursor);
        self
    }

    pub fn key(self, key: impl Hash) -> Self {
        self.with_key(Key::of(key))
    }

    pub(super) fn with_context_menu(mut self, label: &str, focusable: bool) -> Self {
        self.context_focusable = Some(focusable);
        if focusable && self.semantics.is_none() {
            self.semantics = Some((SemanticRole::Group, label.to_owned()));
        }
        self
    }

    pub(super) fn with_key(mut self, key: Key) -> Self {
        self.key = Some(key);
        self
    }

    /// Expose this container as a named group to assistive technology.
    pub fn group(self, label: impl Into<String>) -> Self {
        self.named_semantics(SemanticRole::Group, label)
    }

    /// Expose a list item whose accessible content comes from its children.
    pub fn aria_list_item(self) -> Self {
        self.named_semantics(SemanticRole::ListItem, "")
    }

    /// Expose an assertive live-region message without taking focus.
    pub fn aria_alert(self, message: impl Into<String>) -> Self {
        self.named_semantics(SemanticRole::Alert, message)
    }

    /// Expose a named live log whose children are in chronological order.
    pub fn aria_log(self, label: impl Into<String>) -> Self {
        self.named_semantics(SemanticRole::Log, label)
    }

    pub(crate) fn image_label(self, label: impl Into<String>) -> Self {
        self.named_semantics(SemanticRole::Image, label)
    }

    /// Attach a tooltip without adding a layout child.
    pub fn tooltip(mut self, message: impl Into<String>) -> Self {
        self.tooltip = Some(message.into());
        self
    }

    pub(super) fn named_semantics(mut self, role: SemanticRole, label: impl Into<String>) -> Self {
        self.semantics = Some((role, label.into()));
        self
    }

    /// Set the inherited font size for this container's labels and icons.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = (size.is_finite() && size > 0.).then_some(size);
        self
    }

    /// Set the inherited foreground for this container's labels and icons.
    pub fn text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Let users select and copy this container's text across paragraphs.
    pub fn selectable(mut self, enabled: bool) -> Self {
        self.selectable = enabled;
        self
    }

    /// Enable text selection and supply rich clipboard formats for this container.
    pub fn copy_selection(
        mut self,
        source_menu_label: impl Into<String>,
        format: impl Fn(
            &[plico::SelectedText<'_>],
            plico::SelectionCopyMode,
        ) -> Option<plico::ClipboardContent>
        + 'static,
    ) -> Self {
        self.selectable = true;
        self.copy_provider = Some(crate::selection::CopyProvider {
            format: Box::new(format),
            source_label: source_menu_label.into(),
        });
        self
    }

    /// Submit this container and build its children.

    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        self.show_id(ui, children).1
    }

    pub fn show_id<R>(
        mut self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (crate::NodeId, InnerResponse<R>) {
        let selectable = self.selectable;
        let copy_provider = self.copy_provider.take();
        let tooltip = self.tooltip.take();
        let mut style = ui.label_style;
        style.font_size = self.font_size.unwrap_or(style.font_size);
        style.color = self.text_color.unwrap_or(style.color);
        let (id, mut response, inner) =
            ui.container(self, |ui| ui.with_label_style(style, children));
        finish_flex(ui, id, &mut response, selectable, tooltip.as_deref());
        if let Some(provider) = copy_provider {
            ui.tree.text_selection.copy_providers.insert(id, provider);
        } else if selectable {
            ui.tree.text_selection.copy_providers.remove(&id);
        }
        (id, InnerResponse { inner, response })
    }

    /// Animate translation, scale and group opacity between declarations.
    /// The first placement appears at its target. Subsequent frames sample the
    /// active presentation without redeclaring the view or laying out its children.

    pub fn show_animated<R>(
        mut self,
        ui: &mut Ui<'_>,
        animation: plico::Animation,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        animation.validate();
        let selectable = self.selectable;
        let copy_provider = self.copy_provider.take();
        let tooltip = self.tooltip.take();
        let target = self.presentation.with_opacity(self.style.opacity);
        self.animated_placement = true;
        let mut style = ui.label_style;
        style.font_size = self.font_size.unwrap_or(style.font_size);
        style.color = self.text_color.unwrap_or(style.color);
        let (id, mut response) = ui.widget(self);
        let now = ui.now();
        ui.tree.animate_presentation(id, target, animation, now);
        let inner = ui.with_parent(id, |ui| ui.with_label_style(style, children));
        finish_flex(ui, id, &mut response, selectable, tooltip.as_deref());
        if let Some(provider) = copy_provider {
            ui.tree.text_selection.copy_providers.insert(id, provider);
        } else if selectable {
            ui.tree.text_selection.copy_providers.remove(&id);
        }
        InnerResponse { inner, response }
    }
}

fn finish_flex(
    ui: &mut Ui<'_>,
    id: crate::NodeId,
    response: &mut Response,
    selectable: bool,
    tooltip: Option<&str>,
) {
    response.hovered = ui.is_hovered(id);
    ui.tree.text_selection.set_scope(id, selectable);
    ui.tree.tooltips.set(id, tooltip);
}

impl WidgetSpec for Flex {
    type Widget = FlexWidget;
    type Response = Response;

    fn style_animation(&self) -> Option<plico::Animation> {
        self.style_animation
    }

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let enabled = !self.style.disabled;
        let style = BoxStyle {
            opacity: if self.animated_placement {
                1.
            } else {
                self.style.opacity
            },
            ..self.style
        };
        (
            FlexWidget {
                direction: self.direction,
                style,
                presentation: self.presentation.with_opacity(self.style.opacity),
                animated_placement: self.animated_placement,
                grid_cell: self.grid_cell,
                grid_area: self.grid_area,
                grid_column_span: self.grid_column_span,
                basis: self.basis,
                align_self: self.align_self,
                layout: TaffyLayout::default(),
                glass: PanelGlass::for_material(style.material),
                semantics: self.semantics,
                underline: None,
                toggle_group: self
                    .toggle_group_equal
                    .map(|equal| Box::new(super::toggle_group::GroupFocus::new(equal, self.style))),
                track_hover: self.track_hover,
                sticky_header: self.sticky_header,
                snap_align: self.snap_align,
                context_menu: self
                    .context_focusable
                    .filter(|_| enabled)
                    .map(|focusable| Box::new(super::context_menu::ContextTarget::new(focusable))),
            },
            Response {
                enabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let style = BoxStyle {
            opacity: if self.animated_placement {
                1.
            } else {
                self.style.opacity
            },
            ..self.style
        };
        let presentation = self.presentation.with_opacity(self.style.opacity);
        widget.style.cursor = style.cursor;
        widget.track_hover = self.track_hover;
        if widget.direction != self.direction
            || widget.sticky_header != self.sticky_header
            || widget.snap_align != self.snap_align
            || widget.grid_cell != self.grid_cell
            || widget.grid_area != self.grid_area
            || widget.grid_column_span != self.grid_column_span
            || widget.basis != self.basis
            || widget.align_self != self.align_self
        {
            widget.direction = self.direction;
            widget.sticky_header = self.sticky_header;
            widget.snap_align = self.snap_align;
            widget.grid_cell = self.grid_cell;
            widget.grid_area = self.grid_area;
            widget.grid_column_span = self.grid_column_span;
            widget.basis = self.basis;
            widget.align_self = self.align_self;
            dirty = DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if !self.animated_placement && widget.style.opacity != style.opacity {
            dirty |= DirtyFlags::PLACEMENT;
        }
        if widget.style != style {
            PanelGlass::update(&mut widget.glass, style.material);
            // A color change inside an existing box does not affect its size or
            // whether the box covers an embedded view.
            let same_background_coverage =
                widget.style.background.is_some() == style.background.is_some();
            let recolored = BoxStyle {
                background: style.background,
                hover_background: style.hover_background,
                pressed_background: style.pressed_background,
                border_color: style.border_color,
                opacity: style.opacity,
                ..widget.style
            };
            dirty |= DirtyFlags::PAINT;
            if !same_background_coverage || recolored != style {
                dirty |= DirtyFlags::LAYOUT;
            }
            widget.style = style;
        }
        if !self.animated_placement
            && (widget.animated_placement || widget.presentation != presentation)
        {
            dirty |= DirtyFlags::PLACEMENT;
        }
        widget.animated_placement = self.animated_placement;
        widget.presentation = presentation;
        match (self.toggle_group_equal, &mut widget.toggle_group) {
            (Some(equal), Some(group)) => group.configure(equal, self.style),
            (Some(equal), group @ None) => {
                *group = Some(Box::new(super::toggle_group::GroupFocus::new(
                    equal, self.style,
                )));
            }
            (None, group) => *group = None,
        }
        if widget.semantics != self.semantics {
            widget.semantics = self.semantics;
            dirty |= DirtyFlags::ACCESS;
        }
        match (
            self.context_focusable.filter(|_| !self.style.disabled),
            &mut widget.context_menu,
        ) {
            (Some(focusable), Some(menu)) => menu.focusable = focusable,
            (Some(focusable), target @ None) => {
                *target = Some(Box::new(super::context_menu::ContextTarget::new(focusable)));
                dirty |= DirtyFlags::ACCESS;
            }
            (None, menu) => {
                if menu.take().is_some() {
                    dirty |= DirtyFlags::ACCESS;
                }
            }
        }
        (
            dirty,
            Response {
                enabled: !self.style.disabled,
                ..Response::default()
            },
        )
    }
}

/// Owned builder for empty decorative/spacer boxes (`box_()`, `spacer()`, `divider()`).
#[must_use = "call .show(ui) to render"]
pub struct BoxBuilder {
    key: Option<Key>,
    style: BoxStyle,
}

impl BoxBuilder {
    impl_box_style_methods!(style);

    /// Set the cursor without making this container intercept clicks.
    pub fn cursor(mut self, cursor: crate::CursorStyle) -> Self {
        self.style.cursor = Some(cursor);
        self
    }

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    /// Submit an empty box (no `|_| {}` closure needed!).

    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        let (id, resp) = ui.widget(Flex {
            key: self.key,
            direction: FlexDirection::Column,
            style: self.style,
            style_animation: None,
            presentation: Presentation::default(),
            animated_placement: false,
            grid_cell: None,
            grid_area: None,
            grid_column_span: None,
            basis: None,
            align_self: None,
            semantics: None,
            selectable: false,
            font_size: None,
            text_color: None,
            copy_provider: None,
            tooltip: None,
            context_focusable: None,
            track_hover: false,
            sticky_header: None,
            snap_align: None,
            toggle_group_equal: None,
        });
        ui.tree.text_selection.set_scope(id, false);
        resp
    }

    /// Submit a box that also wraps child content.

    pub fn with<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let (id, response, inner) = ui.container(
            Flex {
                key: self.key,
                direction: FlexDirection::Column,
                style: self.style,
                style_animation: None,
                presentation: Presentation::default(),
                animated_placement: false,
                grid_cell: None,
                grid_area: None,
                grid_column_span: None,
                basis: None,
                align_self: None,
                semantics: None,
                selectable: false,
                font_size: None,
                text_color: None,
                copy_provider: None,
                tooltip: None,
                context_focusable: None,
                track_hover: false,
                sticky_header: None,
                snap_align: None,
                toggle_group_equal: None,
            },
            children,
        );
        ui.tree.text_selection.set_scope(id, false);
        InnerResponse { inner, response }
    }
}

/// Declare a vertical flex container.
#[inline]
pub fn column() -> Flex {
    Flex {
        key: None,
        direction: FlexDirection::Column,
        style: BoxStyle::default(),
        style_animation: None,
        presentation: Presentation::default(),
        animated_placement: false,
        grid_cell: None,
        grid_area: None,
        grid_column_span: None,
        basis: None,
        align_self: None,
        semantics: None,
        selectable: false,
        font_size: None,
        text_color: None,
        copy_provider: None,
        tooltip: None,
        context_focusable: None,
        track_hover: false,
        sticky_header: None,
        snap_align: None,
        toggle_group_equal: None,
    }
}

/// Declare a horizontal flex container.
#[inline]
pub fn row() -> Flex {
    Flex {
        key: None,
        direction: FlexDirection::Row,
        style: BoxStyle::default(),
        style_animation: None,
        presentation: Presentation::default(),
        animated_placement: false,
        grid_cell: None,
        grid_area: None,
        grid_column_span: None,
        basis: None,
        align_self: None,
        semantics: None,
        selectable: false,
        font_size: None,
        text_color: None,
        copy_provider: None,
        tooltip: None,
        context_focusable: None,
        track_hover: false,
        sticky_header: None,
        snap_align: None,
        toggle_group_equal: None,
    }
}

/// Declare a decorative or sized box (empty by default via `.show(ui)`).
#[inline]
pub fn box_() -> BoxBuilder {
    BoxBuilder {
        key: None,
        style: BoxStyle::default(),
    }
}

/// Declare a flexible spacer (`grow: 1`).
#[inline]
pub fn spacer() -> BoxBuilder {
    box_().grow(1.)
}

/// Declare a 1px horizontal hairline divider.
#[inline]
pub fn divider() -> BoxBuilder {
    box_().height(1.).width_full().background(Color::Border)
}
