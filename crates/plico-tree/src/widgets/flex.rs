//! Owned Flexbox container & box primitives backed by Taffy + continuous corners.

use crate::widget::prelude::*;
use taffy::prelude::{GridPlacement, Line, length, line, span};

use crate::{Presentation, style::FlexDirection};

use super::panel_glass::{GlassProgram, PanelGlass, paint_panel};

// The declaration and the retained node share the complete set of extra
// layout inputs, so adding a grid option cannot miss layout invalidation.
#[derive(Default, PartialEq)]
struct FlexLayout {
    direction: FlexDirection,
    grid_cell: Option<([i16; 2], [u16; 2])>,
    grid_area: Option<Line<GridPlacement>>,
    grid_column_span: Option<u16>,
    basis: Option<f32>,
    align_self: Option<taffy::AlignSelf>,
    sticky_header: Option<f32>,
    snap_align: Option<Align>,
}

/// Retained Flexbox container backed by the shared layout graph.
pub struct FlexWidget {
    layout: FlexLayout,
    style: BoxStyle,
    presentation: Presentation,
    animated_placement: bool,
    inert: bool,
    baselines: [Option<f32>; 2],
    pub(super) glass: Option<Box<PanelGlass>>,
    semantics: Option<(SemanticRole, String)>,
    pub(crate) context_menu: Option<Box<super::context_menu::ContextTarget>>,
    track_hover: bool,
    pub(crate) toggle_group: Option<Box<super::toggle_group::GroupFocus>>,
    pub(super) underline: Option<Box<super::selection::underline::Underline>>,
}

impl FlexWidget {
    pub(crate) fn anonymous_layout(&self) -> bool {
        self.semantics.is_none()
    }

    pub(crate) fn bounded_ink(&self) -> bool {
        self.style.clip
            && self.style.elevation.is_none()
            && self.style.material.is_none()
            && self.underline.is_none()
            && !self.focusable()
    }

    pub fn direction(&self) -> FlexDirection {
        self.layout.direction
    }

    pub(crate) fn is_choice_group(&self) -> bool {
        self.semantics.as_ref().is_some_and(|(role, _)| {
            matches!(role, SemanticRole::RadioGroup | SemanticRole::TabList)
        })
    }

    pub(super) fn sticky_header_inset(&self) -> Option<f32> {
        self.layout
            .sticky_header
            .filter(|_| self.style.position != Position::Absolute)
    }

    pub(super) fn scroll_snap_align(&self) -> Option<Align> {
        self.layout.snap_align
    }

    pub fn box_style(&self) -> &BoxStyle {
        &self.style
    }
}

impl Widget for FlexWidget {
    fn is_inert(&self) -> bool {
        self.inert
    }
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
        self.baselines
    }

    fn taffy_style(&self) -> taffy::Style {
        let mut style = self.style.to_taffy_flex(self.layout.direction);
        style.align_self = self.layout.align_self;
        if let Some(basis) = self.layout.basis {
            style.flex_basis = length(basis);
        }
        if let Some(([column, row], [columns, rows])) = self.layout.grid_cell {
            style.grid_column.start = line(column);
            style.grid_row.start = line(row);
            style.grid_column.end = span(columns);
            style.grid_row.end = span(rows);
        }
        if let Some(span_columns) = self.layout.grid_column_span {
            style.grid_column.end = span(span_columns);
        }
        if let Some(area) = &self.layout.grid_area {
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

    fn pointer_cursor(&self) -> Option<CursorStyle> {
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
            self.baselines = [None; 2];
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
        let root_style = self.style.to_taffy_flex(self.layout.direction);
        let (size, baselines) = cx.layout_children_with_baselines(root_style, constraints);
        self.baselines = baselines;
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let style = BoxStyle {
            opacity: 1.,
            ..self.style
        };
        let style = if cx.tree.matches.faces.is_empty() {
            paint_panel(self.glass.as_deref(), style, cx, scene);
            style
        } else {
            super::match_face::paint(self.glass.as_deref(), style, cx, scene)
        };
        cx.paint_box_children(scene, &style);
        if let Some(underline) = &self.underline {
            underline.paint(cx, scene);
        }
        if cx.focus_visible() && self.focusable() {
            cx.paint_focus_ring(scene, &style, 0., Color::Focus, 1.);
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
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
}

/// Owned builder for vertical/horizontal flex containers (`column()`, `row()`).
#[must_use = "call .show(ui, |ui| { ... }) to render"]
#[derive(Default)]
pub struct Flex {
    matched: Option<Key>,
    key: Option<Key>,
    layout: FlexLayout,
    style: BoxStyle,
    glass_program: Option<GlassProgram>,
    style_animation: Option<plico::Animation>,
    layout_animation: Option<plico::Animation>,
    presentation: Presentation,
    animated_placement: bool,
    inert: bool,
    semantics: Option<(SemanticRole, String)>,
    selectable: bool,
    font_size: Option<f32>,
    text_color: Option<Color>,
    copy_provider: Option<crate::selection::CopyProvider>,
    tooltip: Option<String>,
    live: Option<Box<crate::presentation::LiveEffects>>,
    context_focusable: Option<bool>,
    track_hover: bool,
    toggle_group_equal: Option<bool>,
}

impl Flex {
    // During a placement transition opacity belongs to the presentation,
    // so the surface must not apply it a second time.
    fn resolved_presentation(&self) -> (BoxStyle, Presentation) {
        let mut style = self.style;
        if self.animated_placement {
            style.opacity = 1.;
        }
        (style, self.presentation.with_opacity(self.style.opacity))
    }

    plico::builder_setters! {
        pub(super) {
            inert(inert: bool);
            with_toggle_group(equal: bool) => toggle_group_equal = Some(equal);
            with_key(key: Key) => key = Some(key);
            named_semantics(role: SemanticRole, label: impl Into<String>) => semantics = Some((role, label.into()));
        }
    }

    /// Match a unique window-local identity across containers or pages.
    /// The destination owns content and input. Use animate_layout to customize timing.
    pub fn matched_geometry(mut self, key: impl Hash) -> Self {
        self.matched = Some(Key::of(key));
        self.layout_animation
            .get_or_insert(plico::Animation::SMOOTH);
        self
    }

    /// Animate compatible layout lengths, padding, gap, and surface paint.
    /// Frames are sampled by the host and run layout only when geometry changes.
    pub fn animate_style(mut self, animation: plico::Animation) -> Self {
        self.style_animation = Some(crate::style::style_animation(animation));
        self
    }

    plico::builder_setters! {
        /// Receive hover changes in the declaration pass. The container becomes a pointer target.
        track_hover() => track_hover = true;
        /// Mark this container as a resting position on the enclosing scrollport's primary axis.
        snap_align(align: Align) => layout.snap_align = Some(align);
        /// Pin this direct scroll child at the top or left edge of its viewport.
        /// The header remains in the flow and the following header pushes it away.
        sticky_header(inset: f32) => layout.sticky_header = inset.is_finite().then_some(inset.max(0.));
        /// Animate the resolved position and bounds after layout (FLIP). Child
        /// content uses its final layout immediately, without stretching text.
        /// Use clip(true) to reveal content and Ui::animate_positions for moving
        /// children. With animate_style, only paint properties interpolate there.
        animate_layout(animation: plico::Animation) => layout_animation = Some(animation);
        /// Set the preferred size along the parent flex container's main axis.
        flex_basis(basis: f32) => layout.basis = basis.is_finite().then_some(basis.max(0.));
        /// Override cross-axis alignment in the parent flex container.
        align_self(alignment: Align) => layout.align_self = Some(plico::taffy_layout::alignment(alignment));
        /// Set the cursor without making this container intercept clicks.
        cursor(cursor: CursorStyle) => style.cursor = Some(cursor);
        /// Attach a tooltip without adding a layout child.
        tooltip(message: impl Into<String>) => tooltip = Some(message.into());
    }

    pub(crate) fn with_box_style(mut self, style: BoxStyle) -> Self {
        self.style = style;
        self
    }

    impl_box_style_methods!(style, glass_program);

    /// Place the container in a cell of its parent's grid. Lines start at one.
    pub fn grid_cell(self, column: i16, row: i16) -> Self {
        self.grid_cell_span(column, row, 1, 1)
    }

    /// Place a container at one-based grid coordinates with explicit track spans.
    pub fn grid_cell_span(mut self, column: i16, row: i16, columns: u16, rows: u16) -> Self {
        self.layout.grid_area = None;
        self.layout.grid_column_span = None;
        self.layout.grid_cell =
            (column != 0 && row != 0).then_some(([column, row], [columns.max(1), rows.max(1)]));
        self
    }

    pub fn column_span(mut self, columns: u16) -> Self {
        self.layout.grid_area = None;
        self.layout.grid_column_span = Some(columns.max(1));
        self
    }

    pub fn grid_area(mut self, name: &str) -> Self {
        self.layout.grid_cell = None;
        self.layout.grid_column_span = None;
        self.layout.grid_area = Some(Line {
            start: GridPlacement::NamedLine(format!("{name}-start"), 1),
            end: GridPlacement::NamedLine(format!("{name}-end"), 1),
        });
        self
    }

    pub fn reverse(mut self, reverse: bool) -> Self {
        self.layout.direction = match (self.layout.direction, reverse) {
            (FlexDirection::Row | FlexDirection::RowReverse, true) => FlexDirection::RowReverse,
            (FlexDirection::Row | FlexDirection::RowReverse, false) => FlexDirection::Row,
            (_, true) => FlexDirection::ColumnReverse,
            (_, false) => FlexDirection::Column,
        };
        self
    }

    plico::builder_setters! { via presentation {
        /// Move the painted subtree and its input bounds by logical pixels.
        translate(x: f32, y: f32) as translated;
        /// Scale the painted subtree and its input bounds around the center.
        scale(scale: f32) as scaled;
        /// Blur the container and its children together, in logical pixels.
        /// The layout and hit-test bounds are unaffected.
        blur(sigma: f32) as blurred;
    } }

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

    plico::builder_setters! {
        /// Set the inherited font size for this container's labels and icons.
        font_size(size: f32) => font_size = (size.is_finite() && size > 0.).then_some(size);
        /// Set the inherited foreground for this container's labels and icons.
        text_color(color: Color) => text_color = Some(color);
        /// Let users select and copy this container's text across paragraphs.
        selectable(enabled: bool);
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

    /// Bind translation and scale tracks sampled by the host between declarations.
    /// Retarget the application's Animated values and redeclare to replace the tracks.
    /// Reduced motion snaps spatial tracks to their targets.
    pub fn live_pose(mut self, pose: crate::LivePose) -> Self {
        self.live.get_or_insert_with(Box::default).pose = pose;
        self
    }

    /// Multiply group opacity by a host-sampled fade. This non-spatial track
    /// continues under reduced motion. The value is clamped to 0..=1.
    pub fn live_opacity(mut self, opacity: plico::Animated) -> Self {
        self.live.get_or_insert_with(Box::default).opacity = opacity;
        self
    }

    /// Mount a leaf with the same identity, effects and semantics as a populated container.
    pub fn show_empty(self, ui: &mut Ui<'_>) -> Response {
        self.show(ui, |_| {}).response
    }

    child_component!(InnerResponse<C::Response>);

    /// Mount children and return both their result and the container response.
    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        self.show_id(ui, children).1
    }

    pub fn show_id<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (NodeId, InnerResponse<R>) {
        self.mount_children(ui, None, children)
    }

    /// Animate translation, scale and group opacity between declarations.
    /// The first placement appears at its target. Subsequent frames sample the
    /// active presentation without redeclaring the view or laying out its children.
    pub fn show_animated<R>(
        self,
        ui: &mut Ui<'_>,
        animation: plico::Animation,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        animation.validate();
        self.mount_children(ui, Some(animation), children).1
    }

    #[inline]
    fn mount_children<R>(
        mut self,
        ui: &mut Ui<'_>,
        animation: Option<plico::Animation>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (NodeId, InnerResponse<R>) {
        let matched = self.matched;
        let inert = self.inert;
        let selectable = self.selectable;
        let copy_provider = self.copy_provider.take();
        let tooltip = self.tooltip.take();
        let live = self.live.take();
        let target = self.presentation.with_opacity(self.style.opacity);
        self.animated_placement = animation.is_some();
        let mut style = ui.label_style;
        style.font_size = self.font_size.unwrap_or(style.font_size);
        style.color = self.text_color.unwrap_or(style.color);
        let (id, mut response) = ui.widget(self);
        if let Some(key) = matched {
            ui.tree.matches.bindings.insert(id, key);
        } else if !ui.tree.matches.bindings.is_empty() {
            ui.tree.matches.bindings.remove(&id);
        }
        if inert {
            ui.tree.release_input(id);
        }
        let now = ui.now();
        if live.is_some() || ui.tree.live.is_bound(id) {
            ui.tree.bind_live(id, live, now);
        }
        if let Some(animation) = animation {
            ui.tree.animate_presentation(id, target, animation, now);
        }
        let inner = ui.with_parent(id, |ui| ui.with_label_style(style, children));
        finish_flex(ui, id, &mut response, selectable, tooltip.as_deref());
        if let Some(provider) = copy_provider {
            ui.tree.text_selection.copy_providers.insert(id, provider);
        } else if selectable {
            ui.tree.text_selection.copy_providers.remove(&id);
        }
        (id, InnerResponse { inner, response })
    }
}

fn finish_flex(
    ui: &mut Ui<'_>,
    id: NodeId,
    response: &mut Response,
    selectable: bool,
    tooltip: Option<&str>,
) {
    response.hovered = ui.is_hovered(id);
    ui.tree.text_selection.set_scope(id, selectable);
    ui.tree.tooltips.set(id, tooltip);
}

impl WidgetSpec for Flex {
    crate::widget::keyed_spec!(FlexWidget => Response);

    fn layout_animation(&self) -> Option<plico::Animation> {
        self.layout_animation
    }

    fn style_animation(&self) -> Option<plico::Animation> {
        self.style_animation
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let enabled = !self.style.disabled;
        let (style, presentation) = self.resolved_presentation();
        (
            FlexWidget {
                layout: self.layout,
                style,
                presentation,
                animated_placement: self.animated_placement,
                inert: self.inert,
                baselines: [None; 2],
                glass: self.glass_program.map(GlassProgram::panel),
                semantics: self.semantics,
                underline: None,
                toggle_group: self
                    .toggle_group_equal
                    .map(|equal| Box::new(super::toggle_group::GroupFocus::new(equal, self.style))),
                track_hover: self.track_hover,
                context_menu: self
                    .context_focusable
                    .filter(|_| enabled)
                    .map(|focusable| Box::new(super::context_menu::ContextTarget::new(focusable))),
            },
            Response::idle(enabled),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let (style, presentation) = self.resolved_presentation();
        widget.style.cursor = style.cursor;
        widget.track_hover = self.track_hover;
        dirty |= update_fields!(widget, self, LAYOUT_PAINT => layout);
        if widget.style != style {
            PanelGlass::update(&mut widget.glass, self.glass_program);
            dirty |= widget.style.update(style);
        }
        if !self.animated_placement
            && (widget.animated_placement || widget.presentation != presentation)
        {
            dirty |= DirtyFlags::PLACEMENT;
        }
        dirty |= update_fields!(widget, self, PAINT_ACCESS => inert);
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
        dirty |= update_fields!(widget, self, ACCESS => semantics);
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
        (dirty, Response::idle(!self.style.disabled))
    }
}

/// Owned builder for empty decorative/spacer boxes (`box_()`, `spacer()`, `divider()`).
#[must_use = "call .show(ui) to render"]
#[derive(Default)]
pub struct BoxBuilder {
    layout_animation: Option<plico::Animation>,
    key: Option<Key>,
    style: BoxStyle,
    glass_program: Option<GlassProgram>,
}

impl BoxBuilder {
    impl_box_style_methods!(style, glass_program);

    plico::builder_setters! {
        /// Set the cursor without making this container intercept clicks.
        cursor(cursor: CursorStyle) => style.cursor = Some(cursor);
        key(key: impl Hash) => key = Some(Key::of(key));
        /// Animate the resolved box after layout, as in [Flex::animate_layout].
        animate_layout(animation: plico::Animation) => layout_animation = Some(animation);
    }

    /// Submit an empty box (no `|_| {}` closure needed!).
    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        self.into_flex().show_empty(ui)
    }

    /// Submit a box that also wraps child content.
    pub fn with<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        self.into_flex().show(ui, children)
    }

    #[inline]
    fn into_flex(self) -> Flex {
        Flex {
            key: self.key,
            style: self.style,
            glass_program: self.glass_program,
            layout_animation: self.layout_animation,
            ..column()
        }
    }
}

leaf_component!(BoxBuilder => Response);

/// Declare a vertical flex container.
#[inline]
pub fn column() -> Flex {
    Flex::default()
}

/// Declare a horizontal flex container.
#[inline]
pub fn row() -> Flex {
    let mut row = column();
    row.layout.direction = FlexDirection::Row;
    row
}

/// A row of controls with a gap and vertically centered children.
/// Returns the normal flex builder so it can be styled, keyed or wrapped.
#[inline]
pub fn control_row(gap: f32) -> Flex {
    row().align(Align::Center).gap(gap)
}

/// Declare a decorative or sized box (empty by default via `.show(ui)`).
#[inline]
pub fn box_() -> BoxBuilder {
    BoxBuilder::default()
}

/// Declare a flexible spacer (`grow: 1`).
#[inline]
pub fn spacer() -> BoxBuilder {
    box_().grow(1.)
}

/// Declare a 1px horizontal hairline divider.
#[inline]
pub fn divider() -> BoxBuilder {
    box_().size(FULL, 1.).background(Color::Border)
}
