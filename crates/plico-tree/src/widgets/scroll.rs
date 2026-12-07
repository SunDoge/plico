//! Owned `scroll()` viewport widget with wheel handling, rounded clip,
//! and overlay scrollbar thumb with retained offset.
//! Track paging (90% of viewport) and the cursor during thumb drag follow
//! MyGO ui/input.go and ui/runtime.go at e577a4d76f94326295a74b8d543c10faebe784f0.

use std::hash::Hash;

use kurbo::{Affine, Rect, Vec2};
use peniko::Fill;
use plico_renderer::{
    PointerButton, PointerPhase, PointerType, Scene, UiEvent, corner_shape::corner_shape,
    platform::event::PointerId, style::CornerRadii,
};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, Color, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, InnerResponse, LayoutCx, PaintCx,
        Response, Size, Widget, WidgetSpec,
    },
};

mod axis;
mod sticky;
pub use axis::ScrollAxis;

/// A single-axis retained viewport. A scroll changes layout and paint without
/// requiring a declaration pass.
pub struct ScrollWidget {
    pub style: BoxStyle,
    axis: ScrollAxis,
    offset: f32,
    placed_offset: f32,
    headers: sticky::Headers,
    content_extent: f32,
    viewport_extent: f32,
    pending_scroll: Option<ScrollRequest>,
    fit_content: bool,
    zoomed_content: Option<ZoomedContent>,
    semantics: Option<(plico_renderer::SemanticRole, String)>,
    drag: Option<ScrollbarDrag>,
    touch_drag: Option<TouchDrag>,
    declared_row: Option<(f32, usize)>,
    variable: Option<Box<VariableRows>>,
    cross_scroll: Option<Vec<(f32, f32)>>,
    track_offset: bool,
    scrolled_toward_start: bool,
    snap_interval: Option<f32>,
    snap_at: Option<std::time::Duration>,
    pull_to_refresh: bool,
    pull_start: Option<(plico_renderer::PointerId, f64)>,
    refresh_requested: bool,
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

struct ScrollbarDrag {
    pointer: f64,
    fraction: f64,
}

struct TouchDrag {
    pointer: PointerId,
    start_x: f64,
    start_y: f64,
    start_offset: f32,
    active: bool,
}

struct ScrollbarGeometry {
    track: Rect,
    thumb: Rect,
    travel: f64,
}

impl ScrollWidget {
    const OFFSET_EPSILON: f32 = 0.01;

    #[inline]
    pub fn max_scroll(&self) -> f32 {
        (self.content_extent - self.viewport_extent).max(0.)
    }

    #[inline]
    pub fn scrollable(&self) -> bool {
        self.max_scroll() > 0.5
    }
    pub fn axis(&self) -> ScrollAxis {
        self.axis
    }

    /// Current displacement in logical pixels along the scroll axis.
    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub(crate) fn can_scroll_towards(&self, delta: f32) -> bool {
        (delta > 0. && self.max_scroll() - self.offset > Self::OFFSET_EPSILON)
            || (delta < 0. && self.offset > Self::OFFSET_EPSILON)
    }

    fn first_visible_row(&self, height: f32) -> usize {
        (self.offset / height).floor() as usize
    }

    pub(crate) fn take_cross_scroll(&mut self) -> Vec<(f32, f32)> {
        self.cross_scroll
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    fn defer_snap(&mut self, now: std::time::Duration, mut result: EventResult) -> EventResult {
        if result.handled && self.snap_interval.is_some() {
            self.snap_at = Some(now + std::time::Duration::from_millis(120));
            result.request_rebuild = true;
        }
        result
    }

    fn scrollbar(&self, rect: Rect) -> Option<ScrollbarGeometry> {
        if !self.scrollable() || self.style.disabled || !rect.is_finite() || rect.is_zero_area() {
            return None;
        }
        let rect = self.axis.rect(rect);
        let track = Rect::new((rect.x1 - 12.).max(rect.x0), rect.y0, rect.x1, rect.y1);
        let track_height = (track.height() - 4.).max(0.);
        let ratio = f64::from(self.viewport_extent / self.content_extent);
        let thumb_height = (ratio * track_height).clamp(24_f64.min(track_height), track_height);
        let travel = track_height - thumb_height;
        let top = track.y0 + 2. + f64::from(self.offset / self.max_scroll()) * travel;
        let thumb = Rect::new(rect.x1 - 9., top, rect.x1 - 3., top + thumb_height);
        if !thumb.is_finite() {
            return None;
        }
        Some(ScrollbarGeometry {
            track: self.axis.rect(track),
            thumb: self.axis.rect(thumb),
            travel,
        })
    }

    /// Reveal just enough to include the focus ring if the control and ring fit.
    /// MyGO ui/scroll.go at e577a4d76f94326295a74b8d543c10faebe784f0.
    pub(crate) fn reveal_focus(&mut self, bounds: Rect, viewport: Rect, ring: f64) -> Vec2 {
        if !self.scrollable() || self.style.disabled {
            return Vec2::ZERO;
        }
        let bounds = self.axis.rect(bounds);
        let viewport = self
            .axis
            .rect(viewport)
            .inset(-f64::from(self.style.border_width));
        let room = viewport.height();
        let ring = ring.min(((room - bounds.height()) * 0.5).max(0.));
        let start = bounds.y0 - ring;
        let end = bounds.y1 + ring;
        let adjustment = if start < viewport.y0 || end - start > room {
            start - viewport.y0
        } else {
            (end - viewport.y1).max(0.)
        };
        let previous = self.offset;
        self.scroll_to(previous + adjustment as f32);
        self.axis.shift(f64::from(self.offset - previous))
    }

    pub(crate) fn request_offset(&mut self, offset: f32) {
        self.pending_scroll = Some(ScrollRequest::Offset(offset));
    }

    pub(crate) fn scroll_to(&mut self, offset: f32) -> EventResult {
        let next = offset.clamp(0., self.max_scroll());
        if (next - self.offset).abs() <= Self::OFFSET_EPSILON {
            return EventResult::IGNORED;
        }
        self.scrolled_toward_start |= self.track_offset && next < self.offset;
        self.offset = next;
        let window_changed = self
            .declared_row
            .is_some_and(|(height, row)| self.first_visible_row(height) != row);
        EventResult {
            request_rebuild: self.track_offset || window_changed,
            request_paint: true,
            request_layout: true,
            ..EventResult::HANDLED
        }
    }
    /// Move the already laid-out content without measuring it again.
    pub(crate) fn move_content(&mut self, tree: &mut crate::tree::TreeInner, id: crate::NodeId) {
        let shift = self.axis.shift(f64::from(self.placed_offset - self.offset));
        self.placed_offset = self.offset;
        for child in tree.children_of(id) {
            let origin = tree.pod(child).origin;
            tree.set_child_origin(
                child,
                crate::Point::new(origin.x + shift.x as f32, origin.y + shift.y as f32),
            );
        }
        self.place_headers(tree);
    }

    fn place_headers(&self, tree: &mut crate::tree::TreeInner) {
        let padding = self.style.padding;
        let (_, trailing) = self.axis.orient(padding.right, padding.bottom);
        self.headers.position(
            tree,
            self.axis,
            self.offset,
            self.style.border_width,
            self.content_extent - trailing,
        );
    }
}

impl Widget for ScrollWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(self.axis.direction())
    }

    fn interactive(&self) -> bool {
        true
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        None
    }

    fn pointer_overlay(&self, rect: Rect, point: kurbo::Point) -> Option<crate::CursorStyle> {
        self.scrollbar(rect)
            .filter(|bar| bar.track.contains(point))
            .map(|_| crate::CursorStyle::Default)
    }

    fn captured_cursor(&self) -> Option<crate::CursorStyle> {
        self.drag.as_ref().map(|_| crate::CursorStyle::Default)
    }

    fn pointer_priority_children(&self) -> &[crate::NodeId] {
        self.headers.ids()
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let axis = self.axis;
        let mut viewport = axis.size(self.style.resolve_size(
            constraints,
            constraints.max.width,
            constraints.max.height,
        ));
        let padding = self.style.padding;
        let (mut cross_start, mut start) = axis.orient(padding.left, padding.top);
        let (mut cross_end, mut end) = axis.orient(padding.right, padding.bottom);
        let children = cx.children();
        let mut along_inset = 0.;
        let measure_cross = !viewport.width.is_finite();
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
                * if cross_room < 0. {
                    zoom.cross_position
                } else {
                    0.5
                };
            along_inset = (available.height - size.height).max(0.) * 0.5;
            BoxConstraints::tight(axis.size(size))
        } else {
            let inner_cross = (viewport.width - cross_start - cross_end).max(0.);
            BoxConstraints::loose(axis.size(Size::new(inner_cross, f32::INFINITY)))
        };
        let mut measurement = self
            .variable
            .as_deref_mut()
            .map(|list| (&mut list.heights, list.nodes.iter().peekable()));
        let mut measured = false;
        let mut cursor = start + along_inset;
        let mut content_cross = 0_f32;
        self.headers.clear();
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
            if measure_cross && size.width.is_finite() {
                content_cross = content_cross.max(size.width);
            }
            if let Some(inset) = cx
                .tree
                .pod(child)
                .widget
                .as_deref()
                .and_then(|widget| widget.as_any().downcast_ref::<super::flex::FlexWidget>())
                .and_then(super::flex::FlexWidget::sticky_header_inset)
            {
                self.headers.push(child, cursor, size.height, inset);
            }
            cx.place_child(child, axis.point(cross_start, cursor - self.offset));
            cursor += size.height;
        }
        if measure_cross {
            // Intrinsic measurement must give the flex parent a finite cross
            // size. The final layout pass then supplies the allocated width.
            viewport.width =
                (content_cross + cross_start + cross_end).max(axis.size(constraints.min).width);
        }
        self.content_extent = cursor + end + along_inset;
        if self.fit_content || !viewport.height.is_finite() {
            let max_h = match self.style.max_height {
                crate::Length::Px(px) => px.min(viewport.height),
                _ => viewport.height,
            };
            viewport.height = self
                .content_extent
                .clamp(axis.size(constraints.min).height, max_h);
        }
        self.viewport_extent = viewport.height;
        let previous = self.offset;
        self.offset = match self.pending_scroll.take() {
            Some(ScrollRequest::Offset(offset)) => offset,
            Some(ScrollRequest::Delta(delta)) => self.offset + delta,
            Some(ScrollRequest::Reveal { start, .. }) if start < self.offset => start,
            Some(ScrollRequest::Reveal { end, .. }) if end > self.offset + self.viewport_extent => {
                end - self.viewport_extent
            }
            _ => self.offset,
        };
        self.offset = self.offset.clamp(0., self.max_scroll());
        cx.tree.layout_needs_rebuild |= measured;
        if let Some((row_height, row)) = self.declared_row
            && self.first_visible_row(row_height) != row
        {
            cx.tree.layout_needs_rebuild = true;
        }
        if (self.offset - previous).abs() > 0.01 {
            let mut cursor = start + along_inset;
            for child in children {
                cx.place_child(child, axis.point(cross_start, cursor - self.offset));
                cursor += axis.size(cx.tree.pod(child).size).height + self.style.gap;
            }
        }
        self.placed_offset = self.offset;
        self.place_headers(cx.tree);
        axis.size(viewport)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        let clip_shape = corner_shape(
            cx.rect(),
            CornerRadii::uniform(self.style.radius),
            self.style.corner_smoothing,
        );
        scene.push_clip_layer(Affine::IDENTITY, &clip_shape);
        self.headers.paint(cx, scene);

        if let Some(bar) = self.scrollbar(cx.rect()) {
            let thumb = corner_shape(bar.thumb, CornerRadii::uniform(3.), 0.);
            let color = resolve_color(cx.theme(), Color::Muted).multiply_alpha(0.5);
            scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &thumb);
        }
        scene.pop_layer();
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        if let Some((role, label)) = &self.semantics {
            node.role = *role;
            node.label = Some(label.clone());
        }
    }

    fn observe_pointer_down(
        &mut self,
        _cx: &mut EventCx<'_>,
        event: &plico_renderer::PointerEvent,
    ) {
        if self.style.disabled || !self.scrollable() {
            return;
        }
        if event.properties.pointer_type == PointerType::Touch
            && !self.touch_drag.as_ref().is_some_and(|t| t.active)
        {
            self.touch_drag = Some(TouchDrag {
                pointer: event.properties.id,
                start_x: event.position.x,
                start_y: event.position.y,
                start_offset: self.offset,
                active: false,
            });
        }
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        match event {
            // Both pixel and line inputs reach the tree normalized to DIPs
            // by the host. The mode records provenance, not measurement units.
            UiEvent::Wheel(event) => {
                let (x, y) = if event.delta_x == 0. && event.modifiers.shift() {
                    (event.delta_y, 0.)
                } else {
                    (event.delta_x, event.delta_y)
                };
                let (cross, delta) = self.axis.orient(x, y);
                if cross.abs() > delta.abs()
                    && let Some(events) = &mut self.cross_scroll
                {
                    let area = self.axis.rect(cx.rect());
                    let (position, _) = self.axis.orient(event.position.x, event.position.y);
                    let ratio = (position - area.x0) / area.width().max(1.);
                    events.push((ratio as f32, cross as f32));
                    return EventResult::REBUILD;
                }
                let result = self.scroll_to(self.offset + delta as f32);
                self.defer_snap(cx.now, result)
            }
            UiEvent::Pointer(event) => {
                let point = kurbo::Point::new(event.position.x, event.position.y);
                let (_, along) = self.axis.orient(point.x, point.y);
                if let Some((pointer, start)) = self.pull_start
                    && pointer == event.properties.id
                {
                    match event.phase {
                        PointerPhase::Move if along >= start => return EventResult::HANDLED,
                        PointerPhase::Up | PointerPhase::Cancel => {
                            self.pull_start = None;
                            if event.phase == PointerPhase::Up && along - start >= 56. {
                                self.refresh_requested = true;
                                return EventResult::REBUILD;
                            }
                            return EventResult::HANDLED;
                        }
                        _ => {}
                    }
                }
                match event.phase {
                    PointerPhase::Down if event.button == Some(PointerButton::Primary) => {
                        let Some(bar) = self
                            .scrollbar(cx.rect())
                            .filter(|bar| bar.track.contains(point))
                        else {
                            if self.pull_to_refresh && self.offset <= Self::OFFSET_EPSILON {
                                self.pull_start = Some((event.properties.id, along));
                                return EventResult::HANDLED;
                            }
                            return EventResult::IGNORED;
                        };
                        self.snap_at = None;
                        let thumb = self.axis.rect(bar.thumb);
                        if along >= thumb.y0 && along < thumb.y1 {
                            self.drag = Some(ScrollbarDrag {
                                pointer: along,
                                fraction: f64::from(self.offset / self.max_scroll()),
                            });
                            EventResult::HANDLED
                        } else {
                            let page = self.viewport_extent * 0.9;
                            let delta = if along < thumb.y0 { -page } else { page };
                            let result = self.scroll_to(self.offset + delta);
                            self.defer_snap(
                                cx.now,
                                EventResult {
                                    handled: true,
                                    ..result
                                },
                            )
                        }
                    }
                    PointerPhase::Down
                        if event.properties.pointer_type == PointerType::Touch
                            && self.scrollable() =>
                    {
                        self.touch_drag = Some(TouchDrag {
                            pointer: event.properties.id,
                            start_x: event.position.x,
                            start_y: event.position.y,
                            start_offset: self.offset,
                            active: false,
                        });
                        EventResult::HANDLED
                    }
                    PointerPhase::Move if let Some(drag) = &self.drag => {
                        let Some(bar) = self.scrollbar(cx.rect()).filter(|bar| bar.travel > 0.)
                        else {
                            return EventResult::HANDLED;
                        };
                        let fraction = drag.fraction + (along - drag.pointer) / bar.travel;
                        let offset = fraction * f64::from(self.max_scroll());
                        EventResult {
                            handled: true,
                            ..self.scroll_to(offset as f32)
                        }
                    }
                    PointerPhase::Move
                        if self
                            .touch_drag
                            .as_ref()
                            .is_some_and(|t| t.pointer == event.properties.id) =>
                    {
                        let td = self.touch_drag.as_mut().unwrap();
                        let dx = event.position.x - td.start_x;
                        let dy = event.position.y - td.start_y;
                        let (cross, main) = self.axis.orient(dx, dy);
                        if !td.active {
                            if cross.abs() > 6. && cross.abs() > main.abs() {
                                self.touch_drag = None;
                                return EventResult::IGNORED;
                            }
                            if main.abs() < 6. {
                                return EventResult::IGNORED;
                            }
                            td.active = true;
                            td.start_x = event.position.x;
                            td.start_y = event.position.y;
                            return EventResult::HANDLED;
                        }
                        let next_offset = td.start_offset - main as f32;
                        EventResult {
                            handled: true,
                            ..self.scroll_to(next_offset)
                        }
                    }
                    PointerPhase::Up | PointerPhase::Cancel if self.drag.take().is_some() => {
                        self.defer_snap(cx.now, EventResult::HANDLED)
                    }
                    PointerPhase::Up | PointerPhase::Cancel
                        if self
                            .touch_drag
                            .as_ref()
                            .is_some_and(|t| t.pointer == event.properties.id) =>
                    {
                        let was_active = self.touch_drag.take().is_some_and(|t| t.active);
                        if was_active {
                            self.defer_snap(cx.now, EventResult::HANDLED)
                        } else {
                            EventResult::IGNORED
                        }
                    }
                    _ => EventResult::IGNORED,
                }
            }
            _ => EventResult::IGNORED,
        }
    }

    crate::impl_widget_any!();
}

/// Owned single-axis scroll container builder.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Scroll {
    key: Option<Key>,
    style: BoxStyle,
    axis: ScrollAxis,
    request: Option<ScrollRequest>,
    fit_content: bool,
    track_offset: bool,
    track_cross_scroll: bool,
    snap_interval: Option<f32>,
    pull_to_refresh: bool,
    zoomed_content: Option<ZoomedContent>,
    semantics: Option<(plico_renderer::SemanticRole, String)>,
}

impl Scroll {
    impl_box_style_methods!(style);

    /// Change the layout and scrolling axis. The default is vertical.
    pub fn axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;
        self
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

    pub fn track_offset(mut self) -> Self {
        self.track_offset = true;
        self
    }

    /// Snap equal-spaced content after a scroll gesture comes to rest.
    pub fn snap_interval(mut self, interval: f32) -> Self {
        self.snap_interval = (interval.is_finite() && interval > 0.).then_some(interval);
        self
    }

    /// Report a click response when a pull from the leading edge passes the threshold and releases.
    pub fn track_pull_to_refresh(mut self) -> Self {
        self.pull_to_refresh = true;
        self
    }

    pub fn fit_content(mut self) -> Self {
        self.fit_content = true;
        self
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

    #[track_caller]
    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let snap = self.snap_interval;
        let (_id, response, inner) = ui.container(self, |ui| {
            if let Some(interval) = snap {
                snap_scroll_content(ui, interval);
            }
            children(ui)
        });
        InnerResponse { inner, response }
    }

    /// Declare content and return the last laid-out offset along the scroll axis.
    #[track_caller]
    pub fn show_with_offset<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (f32, R) {
        ui.container(self, |ui| {
            let offset = ui
                .current_widget_mut::<ScrollWidget>()
                .map_or(0., |scroll| scroll.offset());
            (offset, children(ui))
        })
        .2
    }

    /// Declare content with its last laid-out offset, maximum offset, and backward scroll intent.
    #[track_caller]
    pub fn show_with_viewport<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>, f32, f32, bool) -> R,
    ) -> R {
        ui.container(self, |ui| {
            let scroll = ui
                .current_widget_mut::<ScrollWidget>()
                .expect("mounted scroll");
            let (offset, max) = (scroll.offset(), scroll.max_scroll());
            let moved_back = std::mem::take(&mut scroll.scrolled_toward_start);
            children(ui, offset, max, moved_back)
        })
        .2
    }

    #[track_caller]
    pub(super) fn show_variable(
        self,
        ui: &mut Ui<'_>,
        count: usize,
        estimate: f32,
        generation: u64,
        children: impl FnOnce(
            &mut Ui<'_>,
            &mut plico::VariableHeights,
            f32,
        ) -> Vec<(usize, crate::NodeId)>,
    ) -> crate::NodeId {
        let width = ui.viewport_width();
        ui.container(self.track_offset(), |ui| {
            let (offset, previous) = {
                let scroll = ui
                    .current_widget_mut::<ScrollWidget>()
                    .expect("mounted scroll");
                (scroll.offset(), scroll.variable.take())
            };
            let mut variable = previous
                .filter(|list| {
                    list.generation == generation
                        && list.estimate == estimate
                        && list.width == width
                })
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
            variable.nodes = children(ui, &mut variable.heights, offset);
            ui.current_widget_mut::<ScrollWidget>()
                .expect("mounted scroll")
                .variable = Some(variable);
        })
        .0
    }

    /// Build a window of fixed-height rows from the retained scroll offset.
    #[track_caller]
    pub(super) fn show_virtual(
        self,
        ui: &mut Ui<'_>,
        row_height: f32,
        children: impl FnOnce(&mut Ui<'_>, usize),
    ) -> crate::NodeId {
        ui.container(self, |ui| {
            let scroll = ui
                .current_widget_mut::<ScrollWidget>()
                .expect("mounted scroll");
            let first_visible = scroll.first_visible_row(row_height);
            scroll.declared_row = Some((row_height, first_visible));
            children(ui, first_visible);
        })
        .0
    }
}

fn snap_scroll_content(ui: &mut Ui<'_>, interval: f32) {
    let now = ui.now();
    let scroll = ui
        .current_widget_mut::<ScrollWidget>()
        .expect("mounted scroll");
    let Some(deadline) = scroll.snap_at else {
        return;
    };
    if now < deadline {
        ui.request_rebuild_at(deadline);
        return;
    }

    scroll.snap_at = None;
    let offset = scroll.offset;
    let end = scroll.max_scroll();
    let nearest = ((offset / interval).round() * interval).min(end);
    let target = if (end - offset).abs() < (nearest - offset).abs() {
        end
    } else {
        nearest
    };
    ui.scroll_content_to(target);
}

impl WidgetSpec for Scroll {
    type Widget = ScrollWidget;
    type Response = Response;

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let enabled = !self.style.disabled;
        (
            ScrollWidget {
                style: self.style,
                axis: self.axis,
                offset: 0.,
                placed_offset: 0.,
                headers: Default::default(),
                content_extent: 0.,
                viewport_extent: 0.,
                pending_scroll: self.request,
                fit_content: self.fit_content,
                zoomed_content: self.zoomed_content,
                semantics: self.semantics,
                drag: None,
                touch_drag: None,
                declared_row: None,
                variable: None,
                cross_scroll: self.track_cross_scroll.then(Vec::new),
                track_offset: self.track_offset,
                scrolled_toward_start: false,
                snap_interval: self.snap_interval,
                snap_at: None,
                pull_to_refresh: self.pull_to_refresh,
                pull_start: None,
                refresh_requested: false,
            },
            Response {
                enabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.axis != self.axis {
            widget.axis = self.axis;
            widget.offset = 0.;
            widget.pending_scroll = None;
            widget.drag = None;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.style != self.style
            || widget.fit_content != self.fit_content
            || widget.zoomed_content != self.zoomed_content
        {
            widget.style = self.style;
            widget.fit_content = self.fit_content;
            widget.zoomed_content = self.zoomed_content;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.semantics != self.semantics {
            widget.semantics = self.semantics;
            dirty |= DirtyFlags::ACCESS;
        }
        widget.declared_row = None;
        widget.track_offset = self.track_offset;
        match (self.track_cross_scroll, &mut widget.cross_scroll) {
            (true, slot @ None) => *slot = Some(Vec::new()),
            (false, slot) => *slot = None,
            _ => {}
        }
        if widget.snap_interval != self.snap_interval {
            widget.snap_interval = self.snap_interval;
            widget.snap_at = None;
        }
        widget.pull_to_refresh = self.pull_to_refresh;
        if !widget.pull_to_refresh || self.style.disabled {
            widget.pull_start = None;
        }
        if self.style.disabled {
            widget.drag = None;
        }
        if let Some(request) = self.request {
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
        fit_content: false,
        track_offset: false,
        track_cross_scroll: false,
        snap_interval: None,
        pull_to_refresh: false,
        zoomed_content: None,
        semantics: None,
    }
}
