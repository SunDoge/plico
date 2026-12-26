//! Owned `scroll()` viewport widget with wheel handling, rounded clip,
//! and overlay scrollbar thumb with retained offset.
//! Track paging (90% of viewport) and the cursor during thumb drag follow
//! MyGO ui/input.go and ui/runtime.go at e577a4d76f94326295a74b8d543c10faebe784f0.

use std::hash::Hash;

use kurbo::{Affine, Rect, Vec2};
use plico_renderer::{Scene, UiEvent, style::CornerRadii};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::BoxStyle,
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, InnerResponse, LayoutCx, PaintCx,
        Response, Size, Widget, WidgetSpec,
    },
};

mod axis;
mod bars;
mod fragments;
mod input;
mod snap;
mod sticky;
mod visibility;
mod wheel_motion;
pub use axis::ScrollAxis;
use input::{ScrollbarDrag, TouchDrag};
pub use snap::{VirtualListSnap, VirtualSnapTargets};

/// Retained viewport that can scroll without requesting a declaration pass.
pub struct ScrollWidget {
    pub style: BoxStyle,
    axis: ScrollAxis,
    primary: AxisPosition,
    secondary: Option<AxisPosition>,
    headers: sticky::Headers,
    fragments: fragments::RowFragments,
    fading_content: std::cell::Cell<Option<Scene>>,
    pending_scroll: Option<ScrollRequest>,
    fit_content: bool,
    fit_cross: bool,
    zoomed_content: Option<ZoomedContent>,
    semantics: Option<(plico_renderer::SemanticRole, String)>,
    drag: Option<ScrollbarDrag>,
    bars: visibility::BarVisibility,
    touch_drag: Option<TouchDrag>,
    wheel_motion: Option<Box<wheel_motion::WheelMotion>>,
    declared_window: Option<DeclaredWindow>,
    virtual_fill_fallback: Option<f32>,
    variable: Option<Box<VariableRows>>,
    cross_scroll: Option<Vec<(f32, f32)>>,
    track_offset: bool,
    scrolled_toward_start: bool,
    snap: Option<Box<snap::SnapState>>,
    snap_at: Option<std::time::Duration>,
    pull_to_refresh: bool,
    pull_start: Option<(plico_renderer::PointerId, f64)>,
    refresh_requested: bool,
}

// Exact windows follow the first visible row. Overscanned lists
// can reuse mounted rows until the viewport leaves their content bounds.
enum DeclaredWindow {
    Row {
        height: f32,
        first: usize,
    },
    Coverage {
        start: f32,
        end: f32,
        viewport: f32,
        stride: Option<f32>,
    },
}

struct VariableRows {
    heights: plico::VariableHeights,
    nodes: Vec<(usize, crate::NodeId)>,
    generation: u64,
    estimate: f32,
    width: f32,
}

#[derive(Clone, Copy)]
enum ScrollRequest {
    Offset(f32),
    Delta(f32),
    Reveal { start: f32, end: f32 },
}

#[derive(Clone, Copy, PartialEq)]
struct ZoomedContent {
    aspect_ratio: f32,
    zoom: f32,
    cross_position: f32,
}

impl ZoomedContent {
    fn size(self, axis: ScrollAxis, available: Size) -> Size {
        let available = axis.size(available);
        let height = (available.width / self.aspect_ratio).min(available.height) * self.zoom;
        axis.size(Size::new(height * self.aspect_ratio, height))
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct AxisPosition {
    pub(crate) offset: f32,
    pub(crate) viewport: f32,
    content: f32,
    placed_offset: f32,
}

impl AxisPosition {
    pub(crate) fn range(self) -> f32 {
        (self.content - self.viewport).max(0.)
    }
}

impl ScrollWidget {
    const OFFSET_EPSILON: f32 = 0.01;

    #[inline]
    pub fn max_scroll(&self) -> f32 {
        self.primary.range()
    }

    #[inline]
    pub fn scrollable(&self) -> bool {
        self.max_scroll() > 0.5 || self.secondary.is_some_and(|axis| axis.range() > 0.5)
    }
    pub fn axis(&self) -> ScrollAxis {
        self.axis
    }

    /// Current displacement in logical pixels along the scroll axis.
    pub fn offset(&self) -> f32 {
        self.primary.offset
    }

    pub(crate) fn can_scroll_towards(&self, delta: f32) -> bool {
        (delta > 0. && self.max_scroll() - self.primary.offset > Self::OFFSET_EPSILON)
            || (delta < 0. && self.primary.offset > Self::OFFSET_EPSILON)
    }

    fn first_visible_row(&self, height: f32) -> usize {
        (self.primary.offset / height).floor() as usize
    }

    fn needs_new_window(&self) -> bool {
        match self.declared_window {
            Some(DeclaredWindow::Row { height, first }) => self.first_visible_row(height) != first,
            Some(DeclaredWindow::Coverage {
                start,
                end,
                viewport,
                stride,
            }) => {
                let axis = self.primary;
                axis.offset < start
                    || axis.offset + axis.viewport > end
                    || axis.viewport * 2. < viewport
                    || stride.is_some_and(|h| (axis.viewport / h).ceil() != (viewport / h).ceil())
            }
            None => false,
        }
    }

    pub(super) fn retain_window(&mut self, start: f32, end: f32, fixed: Option<(f32, f32)>) {
        self.track_offset = false;
        self.declared_window = Some(DeclaredWindow::Coverage {
            start,
            end,
            viewport: fixed.map_or(self.primary.viewport, |v| v.0),
            stride: fixed.map(|v| v.1),
        });
    }

    pub(crate) fn take_cross_scroll(&mut self) -> Vec<(f32, f32)> {
        self.cross_scroll
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    pub(crate) fn position(&self, axis: ScrollAxis) -> Option<AxisPosition> {
        if axis == self.axis {
            Some(self.primary)
        } else {
            self.secondary
        }
    }

    fn secondary_offset(&self) -> f32 {
        self.secondary.map_or(0., |axis| axis.offset)
    }

    fn scroll_axis_to(&mut self, axis: ScrollAxis, offset: f32) -> EventResult {
        self.scroll_axis_with_tolerance(axis, offset, Self::OFFSET_EPSILON)
    }

    fn scroll_axis_with_tolerance(
        &mut self,
        axis: ScrollAxis,
        offset: f32,
        tolerance: f32,
    ) -> EventResult {
        let primary = axis == self.axis;
        let position = if primary {
            &mut self.primary
        } else if let Some(position) = &mut self.secondary {
            position
        } else {
            return EventResult::IGNORED;
        };
        if !offset.is_finite() {
            return EventResult::IGNORED;
        }
        let next = offset.clamp(0., position.range());
        let delta = next - position.offset;
        if delta.abs() <= tolerance {
            return EventResult::IGNORED;
        }
        position.offset = next;
        self.scrolled_toward_start |= primary && self.track_offset && delta < 0.;
        let request_rebuild = primary && (self.track_offset || self.needs_new_window());
        EventResult {
            request_rebuild,
            request_paint: true,
            request_layout: true,
            ..EventResult::HANDLED
        }
    }

    fn scroll_axes_to(&mut self, along: f32, cross: f32) -> EventResult {
        self.scroll_axes_with_tolerance(along, cross, Self::OFFSET_EPSILON)
    }

    fn scroll_axes_with_tolerance(
        &mut self,
        along: f32,
        cross: f32,
        tolerance: f32,
    ) -> EventResult {
        let mut result = self.scroll_axis_with_tolerance(self.axis, along, tolerance);
        let secondary = self.scroll_axis_with_tolerance(self.axis.other(), cross, tolerance);
        result.handled |= secondary.handled;
        result.request_layout |= secondary.request_layout;
        result.request_paint |= secondary.request_paint;
        result
    }

    /// Reveal just enough to include the focus ring if the control and ring fit.
    /// MyGO ui/scroll.go at e577a4d76f94326295a74b8d543c10faebe784f0.
    pub(crate) fn reveal_focus(&mut self, bounds: Rect, viewport: Rect, ring: f64) -> Vec2 {
        self.wheel_motion = None;
        if !self.scrollable() || self.style.disabled {
            return Vec2::ZERO;
        }
        self.snap_at = None;
        self.clear_snap_anchor();
        let viewport = viewport.inset(-f64::from(self.style.border_width));
        let mut moved = Vec2::ZERO;
        for axis in [ScrollAxis::Horizontal, ScrollAxis::Vertical] {
            let Some(position) = self.position(axis).filter(|axis| axis.range() > 0.5) else {
                continue;
            };
            let bounds = axis.rect(bounds);
            let viewport = axis.rect(viewport);
            let room = viewport.height();
            let ring = ring.min(((room - bounds.height()) * 0.5).max(0.));
            let start = bounds.y0 - ring;
            let end = bounds.y1 + ring;
            let adjustment = if start < viewport.y0 || end - start > room {
                start - viewport.y0
            } else {
                (end - viewport.y1).max(0.)
            };
            let delta = self.axis_delta(axis, adjustment as f32);
            self.scroll_axis_to(axis, position.offset + delta);
            let displacement = self.position(axis).unwrap().offset - position.offset;
            moved += axis.shift(f64::from(self.axis_delta(axis, displacement)));
        }
        moved
    }

    fn stop_scroll_motion(&mut self) {
        self.wheel_motion = None;
        self.snap_at = None;
        self.clear_snap_anchor();
    }

    pub(crate) fn request_offset(&mut self, offset: f32) {
        self.stop_scroll_motion();
        self.pending_scroll = Some(ScrollRequest::Offset(offset));
    }

    pub(crate) fn scroll_to(&mut self, offset: f32) -> EventResult {
        self.stop_scroll_motion();
        self.scroll_axis_to(self.axis, offset)
    }

    /// Move the already laid-out content without measuring it again.
    pub(crate) fn move_content(&mut self, tree: &mut crate::tree::TreeInner, id: crate::NodeId) {
        if self.primary.placed_offset != self.primary.offset
            || self
                .secondary
                .is_some_and(|axis| axis.placed_offset != axis.offset)
        {
            self.bars.reveal(tree.event_time);
        }
        let mut shift = self.axis.shift(f64::from(
            self.logical_delta(self.primary.placed_offset - self.primary.offset),
        ));
        self.fragments.reset();
        self.fading_content.set(None);
        self.primary.placed_offset = self.primary.offset;
        let cross_axis = self.axis.other();
        if let Some(mut position) = self.secondary {
            shift += cross_axis.shift(f64::from(
                self.axis_delta(cross_axis, position.placed_offset - position.offset),
            ));
            position.placed_offset = position.offset;
            self.secondary = Some(position);
        }
        for index in 0..tree.pod(id).children.len() {
            let child = tree.pod(id).children[index].1;
            let origin = &mut tree.pod_mut(child).origin;
            origin.x += shift.x as f32;
            origin.y += shift.y as f32;
        }
        self.place_headers(tree);
    }

    fn place_headers(&self, tree: &mut crate::tree::TreeInner) {
        let padding = self.style.padding;
        let rtl = self.horizontal_rtl();
        let (_, trailing) = self.axis.orient(
            if rtl { padding.left } else { padding.right },
            padding.bottom,
        );
        self.headers.position(
            tree,
            self.axis,
            self.primary.offset,
            self.style.border_width,
            self.primary.content - trailing,
            rtl.then_some(self.primary.viewport),
        );
    }
}

impl Widget for ScrollWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(self.axis.direction())
    }

    crate::widget::capabilities!(interactive = true, clips_children = true);

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        None
    }

    fn pointer_overlay(&self, rect: Rect, point: kurbo::Point) -> Option<crate::CursorStyle> {
        self.bars_accept_press()
            .then(|| self.scrollbar_at(rect, point))
            .flatten()
            .map(|_| crate::CursorStyle::Default)
    }

    fn retains_focus_on_pointer(&self, rect: Rect, point: kurbo::Point) -> bool {
        self.pointer_overlay(rect, point).is_some()
    }

    fn captured_cursor(&self) -> Option<crate::CursorStyle> {
        self.drag.as_ref().map(|_| crate::CursorStyle::Default)
    }

    fn pointer_priority_children(&self) -> &[crate::NodeId] {
        self.headers.ids()
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.fragments.reset();
        self.fading_content.set(None);
        self.bars.timed = cx.tree.animate_scroll;
        let old_offsets = [
            self.primary.placed_offset,
            self.secondary.map_or(0., |axis| axis.placed_offset),
        ];
        let axis = self.axis;
        let mut viewport = axis.size(self.style.resolve_size(
            constraints,
            constraints.max.width,
            constraints.max.height,
        ));
        if !viewport.height.is_finite()
            && let Some(fallback) = self.virtual_fill_fallback
        {
            viewport.height = fallback.max(axis.size(constraints.min).height);
        }
        let padding = self.style.padding;
        let (mut cross_start, mut start) = axis.orient(padding.left, padding.top);
        let (mut cross_end, mut end) = axis.orient(padding.right, padding.bottom);
        let rtl = self.horizontal_rtl();
        let both_axes = self.secondary.is_some();
        let rtl_cross = both_axes && axis == ScrollAxis::Vertical && self.rtl();
        if rtl {
            std::mem::swap(&mut start, &mut end);
        }
        if rtl_cross {
            std::mem::swap(&mut cross_start, &mut cross_end);
        }
        let children = cx.children();
        let mut along_inset = 0.;
        let measure_cross = self.fit_cross || !viewport.width.is_finite();
        let child_limit = if let Some(zoom) = self.zoomed_content
            && children.len() == 1
            && !measure_cross
            && viewport.height.is_finite()
        {
            // The fitted image uses the scrollport's actual content box.
            let border = self.style.border_width;
            cross_start += border;
            cross_end += border;
            start += border;
            end += border;
            let available = Size::new(
                (viewport.width - cross_start - cross_end).max(0.),
                (viewport.height - start - end).max(0.),
            );
            let size = zoom.size(axis, available);
            let cross_room = available.width - size.width;
            cross_start += cross_room
                * if cross_room < 0. && !both_axes {
                    zoom.cross_position
                } else if cross_room < 0. {
                    0.
                } else {
                    0.5
                };
            along_inset = (available.height - size.height).max(0.) * 0.5;
            BoxConstraints::tight(axis.size(size))
        } else {
            let inner_cross = if both_axes {
                f32::INFINITY
            } else {
                (viewport.width - cross_start - cross_end).max(0.)
            };
            BoxConstraints::loose(axis.size(Size::new(inner_cross, f32::INFINITY)))
        };
        let measure_only =
            (self.snap.is_some() || self.declared_window.is_some()) && cx.tree.is_measuring();
        let mut measurement = self
            .variable
            .as_deref_mut()
            .filter(|_| !measure_only)
            .map(|list| (&mut list.heights, list.nodes.iter().peekable()));
        let mut measured = false;
        let mut cursor = start + along_inset;
        let mut content_cross = 0_f32;
        if !measure_only {
            self.headers.clear();
            if let Some(snap) = &mut self.snap {
                snap.clear_areas();
            }
        }
        for (index, child) in children.iter().copied().enumerate() {
            if index > 0 {
                cursor += self.style.gap;
            }
            let size = axis.size(cx.layout_child(child, child_limit));
            if let Some((heights, rows)) = &mut measurement
                && rows.peek().is_some_and(|(_, node)| *node == child)
            {
                let (row, _) = rows.next().unwrap();
                measured |= heights.set(*row, size.height);
            }
            if (measure_cross || both_axes) && size.width.is_finite() {
                content_cross = content_cross.max(size.width);
            }
            if !measure_only
                && let Some(inset) = cx
                    .tree
                    .pod(child)
                    .widget_ref::<super::flex::FlexWidget>()
                    .and_then(super::flex::FlexWidget::sticky_header_inset)
            {
                self.headers.push(child, cursor, size.height, inset);
            }
            if !measure_only && let Some(snap) = &mut self.snap {
                snap.collect(cx.tree, child, axis, rtl, cursor - start);
            }
            if !measure_only && !rtl && !both_axes {
                cx.tree.set_child_placement(
                    child,
                    axis.point(cross_start, cursor - self.primary.offset),
                    axis.point(cross_start, cursor),
                );
            }
            cursor += size.height;
        }
        if measure_cross {
            // Intrinsic measurement must give the flex parent a finite cross
            // size. The final layout pass then supplies the allocated width.
            viewport.width = (content_cross + cross_start + cross_end).clamp(
                axis.size(constraints.min).width,
                axis.size(constraints.max).width,
            );
        }
        let content_extent = cursor + end + along_inset;
        if self.fit_content || !viewport.height.is_finite() {
            let max_h = match axis.orient(self.style.max_width, self.style.max_height).1 {
                crate::Length::Px(px) => px.min(viewport.height),
                _ => viewport.height,
            };
            viewport.height = content_extent.clamp(axis.size(constraints.min).height, max_h);
        }
        // Taffy can ask for a zero-height intrinsic size before allocating
        // the viewport. Only the final size can move a remembered destination.
        if measure_only {
            cx.tree.defer_intrinsic_placement();
            return axis.size(viewport);
        }
        // A wheel jump can land on the estimated end before the last rows
        // have been measured. Keep the trailing edge anchored through reflow.
        let at_end = measured
            && self.max_scroll() > Self::OFFSET_EPSILON
            && (self.primary.offset - self.max_scroll()).abs() <= Self::OFFSET_EPSILON;
        self.primary.content = content_extent;
        if let Some(position) = &mut self.secondary {
            let initialize = position.viewport <= 0.;
            position.content = content_cross + cross_start + cross_end;
            position.viewport = viewport.width;
            let range = position.range();
            if initialize && let Some(zoom) = self.zoomed_content {
                position.offset = range * zoom.cross_position;
            }
            position.offset = position.offset.clamp(0., range);
            position.placed_offset = position.offset;
        }
        self.primary.viewport = viewport.height;
        let previous = self.primary.offset;
        let request = self.pending_scroll.take();
        self.primary.offset = match request {
            Some(ScrollRequest::Offset(offset)) => offset,
            Some(ScrollRequest::Delta(delta)) => self.primary.offset + delta,
            Some(ScrollRequest::Reveal { start, .. }) if start < self.primary.offset => start,
            Some(ScrollRequest::Reveal { end, .. })
                if end > self.primary.offset + self.primary.viewport =>
            {
                end - self.primary.viewport
            }
            None if at_end => self.max_scroll(),
            _ => self.primary.offset,
        };
        self.primary.offset = self.primary.offset.clamp(0., self.max_scroll());
        let snap_viewport = self.snap_viewport();
        let range = self.max_scroll();
        let goal = self.primary_wheel_target();
        if let Some(snap) = &mut self.snap
            && let Some(target) = snap.prepare_reflow(
                self.primary.offset,
                goal,
                (snap_viewport, range),
                request.is_some(),
                self.snap_at.is_some(),
                self.variable.as_mut().map(|rows| &mut rows.heights),
            )
        {
            if let Some(was) = goal {
                if was != target {
                    self.queue_primary_wheel_target(target, cx.tree.event_time);
                }
            } else {
                self.primary.offset = target;
            }
        }
        self.constrain_wheel_motion();
        cx.tree.layout_needs_rebuild |= measured;
        cx.tree.layout_needs_rebuild |= self.needs_new_window();
        if rtl || both_axes || (self.primary.offset - previous).abs() > Self::OFFSET_EPSILON {
            let mut cursor = start + along_inset;
            let cross_offset = self.secondary_offset();
            for child in children {
                let size = axis.size(cx.tree.pod(child).size);
                let extent = size.height;
                let position = |cross, along| {
                    axis.point(
                        if rtl_cross {
                            viewport.width - cross - size.width
                        } else {
                            cross
                        },
                        if rtl {
                            viewport.height - along - extent
                        } else {
                            along
                        },
                    )
                };
                cx.tree.set_child_placement(
                    child,
                    position(cross_start - cross_offset, cursor - self.primary.offset),
                    position(cross_start, cursor),
                );
                cursor += extent + self.style.gap;
            }
        }
        self.primary.placed_offset = self.primary.offset;
        if !self.scrollable() {
            self.bars.reset();
        } else if old_offsets != [self.primary.offset, self.secondary_offset()] {
            self.bars.reveal(cx.tree.event_time);
        }
        self.place_headers(cx.tree);
        axis.size(viewport)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        scene.push_box_clip(
            Affine::IDENTITY,
            cx.rect(),
            CornerRadii::uniform(self.style.radius),
            self.style.corner_smoothing,
        );
        let (alpha, fading) = if self.scrollable() && !self.style.disabled {
            self.bars.opacity(cx, self.drag.is_some())
        } else {
            (0., false)
        };
        cx.paint_timed_content(scene, &self.fading_content, fading, |cx, content| {
            if self.headers.ids().is_empty() {
                self.fragments.paint(cx, content);
            } else {
                self.headers.paint(cx, content);
            }
        });
        self.bars.shown.set(alpha > 0.);
        self.paint_scrollbar(ScrollAxis::Vertical, cx.rect(), cx.theme(), alpha, scene);
        self.paint_scrollbar(ScrollAxis::Horizontal, cx.rect(), cx.theme(), alpha, scene);
        scene.pop_layer();
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        if let Some((role, label)) = &self.semantics {
            node.role = *role;
            node.label = Some(label.clone());
        }
    }

    fn gesture_axis(&self, down: &plico_renderer::PointerEvent) -> Option<crate::GestureAxis> {
        if down.properties.pointer_type != plico_renderer::PointerType::Touch
            || self.style.disabled
            || !self.scrollable()
        {
            return None;
        }
        Some(if self.secondary.is_some() {
            crate::GestureAxis::Both
        } else {
            match self.axis {
                ScrollAxis::Horizontal => crate::GestureAxis::Horizontal,
                ScrollAxis::Vertical => crate::GestureAxis::Vertical,
            }
        })
    }

    fn observe_pointer_down(
        &mut self,
        _cx: &mut EventCx<'_>,
        event: &plico_renderer::PointerEvent,
    ) {
        self.observe_touch_down(event);
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        self.handle_scroll_event(cx, event)
    }
}

/// Owned scroll container builder.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Scroll {
    key: Option<Key>,
    style: BoxStyle,
    axis: ScrollAxis,
    request: Option<ScrollRequest>,
    both_axes: bool,
    virtual_fill_fallback: Option<f32>,
    fit_content: bool,
    fit_cross: bool,
    track_offset: bool,
    track_cross_scroll: bool,
    snap_mode: plico::Snap,
    virtual_snap: Option<snap::VirtualRows>,
    pull_to_refresh: bool,
    zoomed_content: Option<ZoomedContent>,
    semantics: Option<(plico_renderer::SemanticRole, String)>,
}

impl Scroll {
    impl_box_style_methods!(style);

    plico::builder_setters! {
        /// Change the layout and scrolling axis. The default is vertical.
        axis(axis: ScrollAxis);
        /// Allow overflow to scroll in both directions. The configured axis
        /// still controls child flow, snapping and the primary offset API.
        both_axes() => both_axes = true;
    }

    pub fn aria_label(self, label: impl Into<String>) -> Self {
        self.named_semantics(plico_renderer::SemanticRole::Group, label)
    }

    pub(super) fn named_semantics(
        mut self,
        role: plico_renderer::SemanticRole,
        label: impl Into<String>,
    ) -> Self {
        self.semantics = Some((role, label.into()));
        self
    }

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    /// Request a declaration when interaction changes the scroll offset.
    pub(super) fn track_cross_scroll(mut self, track: bool) -> Self {
        self.track_cross_scroll = track;
        self
    }

    plico::builder_setters! {
        track_offset() => track_offset = true;
        /// Rest at the marked content positions on the primary scrolling axis.
        snap(mode: plico::Snap) => snap_mode = mode;
    }

    pub(super) fn virtual_snap(
        mut self,
        count: usize,
        stride: Option<f32>,
        snap: VirtualListSnap<'_>,
    ) -> Self {
        self = self.snap(snap.mode);
        if snap.mode != plico::Snap::None {
            self.virtual_snap = Some(snap::VirtualRows::new(count, stride, snap));
        }
        self
    }

    plico::builder_setters! {
        /// Report a click response when a pull from the leading edge passes the threshold and releases.
        track_pull_to_refresh() => pull_to_refresh = true;
        fit_content() => fit_content = true;
        /// Size the viewport to its content perpendicular to the scrolling axis.
        fit_cross_axis() => fit_cross = true;
    }

    /// Fit the sole child to the viewport at its width-to-height ratio, then zoom it.
    /// Overflow scrolls along the configured axis. Across that axis, a value of
    /// 0 shows the leading edge, 0.5 the center, and 1 the trailing edge.
    pub fn zoomed_content(mut self, aspect_ratio: f32, zoom: f32, cross_position: f32) -> Self {
        self.zoomed_content =
            (aspect_ratio.is_finite() && aspect_ratio > 0.).then(|| ZoomedContent {
                aspect_ratio,
                zoom: if zoom.is_finite() { zoom.max(1.) } else { 1. },
                cross_position: if cross_position.is_finite() {
                    cross_position.clamp(0., 1.)
                } else {
                    0.5
                },
            });
        self
    }

    /// Set the offset in logical pixels along the scroll axis for this declaration.
    /// The offset is clamped using the resulting content and viewport sizes.
    pub fn scroll_to(mut self, offset: f32) -> Self {
        self.request = offset.is_finite().then_some(ScrollRequest::Offset(offset));
        self
    }

    /// Move the viewport by a relative displacement in logical pixels.
    pub fn scroll_by(mut self, delta: f32) -> Self {
        self.request = (delta != 0. && delta.is_finite()).then_some(ScrollRequest::Delta(delta));
        self
    }

    /// Scroll the viewport so the interval along its axis is visible.
    pub fn reveal_range(mut self, range: Option<(f32, f32)>) -> Self {
        self.request = range.map(|(start, end)| ScrollRequest::Reveal { start, end });
        self
    }

    /// Reveal an item in a uniformly spaced list along the viewport's axis.
    pub fn reveal_item(self, index: Option<usize>, extent: f32) -> Self {
        self.reveal_range(index.map(|i| {
            let start = i as f32 * extent;
            (start, start + extent)
        }))
    }

    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let (_id, response, inner) = ui.container(self, children);
        InnerResponse { inner, response }
    }

    /// Mount a single layout inside this viewport. Its padding and spacing
    /// scroll with the content, while the viewport and its scrollbar stay put.
    pub fn show_content<R>(
        self,
        ui: &mut Ui<'_>,
        layout: super::Flex,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        self.show(ui, |ui| layout.show(ui, children).inner)
    }

    /// Declare content and return the last laid-out primary offset.
    /// Use `.track_offset()` when the declaration depends on this value.
    pub fn show_with_offset<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (f32, R) {
        let track = self.track_offset;
        let (id, _, (offset, result)) = ui.container(self, |ui| {
            let offset = ui
                .current_widget_mut::<ScrollWidget>()
                .expect("mounted scroll")
                .offset();
            (offset, children(ui))
        });
        if track {
            observe_scroll_feedback(ui, id, offset, None);
        }
        (offset, result)
    }

    /// Declare content with its last laid-out offset, maximum offset, and backward scroll intent.
    /// Use `.track_offset()` to track changes in the offset and range.
    pub fn show_with_viewport<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>, f32, f32, bool) -> R,
    ) -> R {
        self.show_with_viewport_response(ui, children).inner
    }

    /// As `show_with_viewport`, also returning the interaction response (including
    /// a completed pull-to-refresh gesture) from the same declaration.
    pub fn show_with_viewport_response<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>, f32, f32, bool) -> R,
    ) -> InnerResponse<R> {
        let track = self.track_offset;
        let (id, response, ((offset, max), inner)) = ui.container(self, |ui| {
            let scroll = ui
                .current_widget_mut::<ScrollWidget>()
                .expect("mounted scroll");
            let (offset, max) = (scroll.offset(), scroll.max_scroll());
            let moved_back = std::mem::take(&mut scroll.scrolled_toward_start);
            ((offset, max), children(ui, offset, max, moved_back))
        });
        if track {
            observe_scroll_feedback(ui, id, offset, Some(max));
        }
        InnerResponse { inner, response }
    }

    pub(super) fn show_variable(
        mut self,
        ui: &mut Ui<'_>,
        count: usize,
        estimate: f32,
        generation: u64,
        fill_fallback: Option<f32>,
        children: impl FnOnce(
            &mut Ui<'_>,
            &mut plico::VariableHeights,
            f32,
            f32,
            &mut Vec<(usize, crate::NodeId)>,
        ),
    ) -> crate::NodeId {
        self.virtual_fill_fallback = fill_fallback;
        let width = ui.viewport_width();
        ui.container(self.track_offset(), |ui| {
            let (offset, viewport, previous) = {
                let scroll = ui
                    .current_widget_mut::<ScrollWidget>()
                    .expect("mounted scroll");
                (
                    scroll.offset(),
                    scroll.primary.viewport,
                    scroll.variable.take(),
                )
            };
            let mut variable = previous
                .filter(|list| list.generation == generation && list.estimate == estimate)
                .unwrap_or_else(|| {
                    Box::new(VariableRows {
                        heights: plico::VariableHeights::with_estimate(count, estimate),
                        nodes: Vec::new(),
                        generation,
                        estimate,
                        width,
                    })
                });
            variable.heights.resize(count);
            if variable.width != width {
                variable.width = width;
                variable.heights.clear_measurements();
            }
            variable.nodes.clear();
            children(
                ui,
                &mut variable.heights,
                offset,
                viewport,
                &mut variable.nodes,
            );
            ui.current_widget_mut::<ScrollWidget>()
                .expect("mounted scroll")
                .variable = Some(variable);
        })
        .0
    }

    /// Build a window of fixed-height rows from the retained scroll offset.
    pub(super) fn show_virtual(
        mut self,
        ui: &mut Ui<'_>,
        row_height: f32,
        fill_fallback: Option<f32>,
        children: impl FnOnce(&mut Ui<'_>, usize, f32),
    ) -> crate::NodeId {
        self.virtual_fill_fallback = fill_fallback;
        ui.container(self, |ui| {
            let scroll = ui
                .current_widget_mut::<ScrollWidget>()
                .expect("mounted scroll");
            scroll.variable = None;
            let first_visible = scroll.first_visible_row(row_height);
            scroll.declared_window = Some(DeclaredWindow::Row {
                height: row_height,
                first: first_visible,
            });
            let viewport = scroll.primary.viewport;
            children(ui, first_visible, viewport);
        })
        .0
    }
}

pub(super) fn reconcile_virtual_snap(ui: &mut Ui<'_>, count: usize, key: &dyn Fn(usize) -> Key) {
    if let Some(snap) = ui
        .current_widget_mut::<ScrollWidget>()
        .and_then(|scroll| scroll.snap.as_mut())
    {
        snap.reconcile_row(count, key);
    }
}

fn observe_scroll_feedback(ui: &mut Ui<'_>, id: crate::NodeId, offset: f32, max: Option<f32>) {
    ui.tree.layout_observers.push(Box::new(move |tree| {
        tree.get_widget::<ScrollWidget>(id).is_some_and(|scroll| {
            scroll.offset() != offset || max.is_some_and(|max| scroll.max_scroll() != max)
        })
    }));
}

impl WidgetSpec for Scroll {
    crate::widget::keyed_spec!(ScrollWidget => Response);

    fn mount(self) -> (Self::Widget, Self::Response) {
        let enabled = !self.style.disabled;
        (
            ScrollWidget {
                style: self.style,
                axis: self.axis,
                primary: AxisPosition::default(),
                secondary: self.both_axes.then(AxisPosition::default),
                headers: Default::default(),
                fragments: Default::default(),
                fading_content: Default::default(),
                pending_scroll: self.request,
                fit_content: self.fit_content,
                fit_cross: self.fit_cross,
                zoomed_content: self.zoomed_content,
                semantics: self.semantics,
                drag: None,
                bars: visibility::BarVisibility::default(),
                touch_drag: None,
                wheel_motion: None,
                declared_window: None,
                virtual_fill_fallback: self.virtual_fill_fallback,
                variable: None,
                cross_scroll: self.track_cross_scroll.then(Vec::new),
                track_offset: self.track_offset,
                scrolled_toward_start: false,
                snap: (self.snap_mode != plico::Snap::None)
                    .then(|| Box::new(snap::SnapState::new(self.snap_mode, self.virtual_snap))),
                snap_at: None,
                pull_to_refresh: self.pull_to_refresh,
                pull_start: None,
                refresh_requested: false,
            },
            Response::idle(enabled),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let axis_changed = widget.axis != self.axis;
        if axis_changed {
            widget.axis = self.axis;
            widget.primary.offset = 0.;
            widget.pending_scroll = None;
        }
        if axis_changed || widget.secondary.is_some() != self.both_axes {
            widget.secondary = self.both_axes.then(AxisPosition::default);
            widget.drag = None;
            widget.touch_drag = None;
            widget.wheel_motion = None;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        dirty |= widget.style.update(self.style);
        if widget.fit_content != self.fit_content
            || widget.fit_cross != self.fit_cross
            || widget.zoomed_content != self.zoomed_content
            || widget.virtual_fill_fallback != self.virtual_fill_fallback
        {
            widget.fit_content = self.fit_content;
            widget.fit_cross = self.fit_cross;
            widget.virtual_fill_fallback = self.virtual_fill_fallback;
            if widget.zoomed_content != self.zoomed_content && self.zoomed_content.is_some() {
                widget.secondary = self.both_axes.then(AxisPosition::default);
            }
            widget.zoomed_content = self.zoomed_content;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        dirty.update(&mut widget.semantics, self.semantics, DirtyFlags::ACCESS);
        widget.declared_window = None;
        widget.track_offset = self.track_offset;
        match (self.track_cross_scroll, &mut widget.cross_scroll) {
            (true, slot @ None) => *slot = Some(Vec::new()),
            (false, slot) => *slot = None,
            _ => {}
        }
        if widget
            .snap
            .as_ref()
            .map_or(plico::Snap::None, |state| state.mode)
            != self.snap_mode
        {
            widget.snap = (self.snap_mode != plico::Snap::None)
                .then(|| Box::new(snap::SnapState::new(self.snap_mode, self.virtual_snap)));
            widget.snap_at = None;
            widget.wheel_motion = None;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        } else if let Some(snap) = &mut widget.snap
            && snap.virtual_rows != self.virtual_snap
        {
            snap.virtual_rows = self.virtual_snap;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        widget.pull_to_refresh = self.pull_to_refresh;
        if !widget.pull_to_refresh || self.style.disabled {
            widget.pull_start = None;
        }
        if self.style.disabled {
            widget.snap_at = None;
            widget.bars.reset();
            widget.drag = None;
            widget.touch_drag = None;
            widget.wheel_motion = None;
        }
        if let Some(request) = self.request {
            widget.wheel_motion = None;
            widget.pending_scroll = Some(request);
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (
            dirty,
            Response {
                enabled: !self.style.disabled,
                clicked: std::mem::take(&mut widget.refresh_requested) && !self.style.disabled,
                ..Response::default()
            },
        )
    }
}

/// Declare a bounded scroll container.
#[inline]
pub fn scroll() -> Scroll {
    Scroll {
        key: None,
        style: BoxStyle::default(),
        axis: ScrollAxis::Vertical,
        request: None,
        both_axes: false,
        virtual_fill_fallback: None,
        fit_content: false,
        fit_cross: false,
        track_offset: false,
        track_cross_scroll: false,
        snap_mode: plico::Snap::None,
        virtual_snap: None,
        pull_to_refresh: false,
        zoomed_content: None,
        semantics: None,
    }
}
