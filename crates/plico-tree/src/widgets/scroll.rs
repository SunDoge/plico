//! Owned `scroll()` viewport widget with wheel handling, rounded clip,
//! and overlay scrollbar thumb with retained offset.
//! Track paging (90% of viewport) and the cursor during thumb drag follow
//! MyGO ui/input.go and ui/runtime.go at e577a4d76f94326295a74b8d543c10faebe784f0.

use std::hash::Hash;

use kurbo::{Affine, Rect, Vec2};
use peniko::Fill;
use plico_renderer::{
    PointerButton, PointerPhase, Scene, UiEvent, corner_shape::corner_shape, style::CornerRadii,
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
pub use axis::ScrollAxis;

/// A single-axis retained viewport. A scroll changes layout and paint without
/// requiring a declaration pass.
pub struct ScrollWidget {
    pub style: BoxStyle,
    axis: ScrollAxis,
    offset: f32,
    content_extent: f32,
    viewport_extent: f32,
    pending_scroll: Option<ScrollRequest>,
    fit_content: bool,
    aria_label: Option<String>,
    drag: Option<ScrollbarDrag>,
    declared_row: Option<(f32, usize)>,
}

#[derive(Clone, Copy)]
enum ScrollRequest {
    Offset(f32),
    Reveal { start: f32, end: f32 },
}

struct ScrollbarDrag {
    pointer: f64,
    fraction: f64,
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

    fn scrollbar(&self, rect: Rect) -> Option<ScrollbarGeometry> {
        if !self.scrollable() || self.style.disabled || rect.is_zero_area() {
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

    pub(crate) fn scroll_to(&mut self, offset: f32) -> EventResult {
        let next = offset.clamp(0., self.max_scroll());
        if (next - self.offset).abs() <= Self::OFFSET_EPSILON {
            return EventResult::IGNORED;
        }
        self.offset = next;
        EventResult {
            request_paint: true,
            request_layout: true,
            ..EventResult::HANDLED
        }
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
        let (cross_start, start) = axis.orient(padding.left, padding.top);
        let (cross_end, end) = axis.orient(padding.right, padding.bottom);
        let inner_cross = (viewport.width - cross_start - cross_end).max(0.);
        let child_limit = BoxConstraints::loose(axis.size(Size::new(inner_cross, f32::INFINITY)));
        let children = cx.children();
        let mut cursor = start;
        for (index, child) in children.iter().copied().enumerate() {
            if index > 0 {
                cursor += self.style.gap;
            }
            let size = axis.size(cx.layout_child(child, child_limit));
            cx.place_child(child, axis.point(cross_start, cursor - self.offset));
            cursor += size.height;
        }
        self.content_extent = cursor + end;
        if self.fit_content {
            viewport.height = self
                .content_extent
                .clamp(axis.size(constraints.min).height, viewport.height);
        }
        self.viewport_extent = viewport.height;
        let previous = self.offset;
        self.offset = match self.pending_scroll.take() {
            Some(ScrollRequest::Offset(offset)) => offset,
            Some(ScrollRequest::Reveal { start, .. }) if start < self.offset => start,
            Some(ScrollRequest::Reveal { end, .. }) if end > self.offset + self.viewport_extent => {
                end - self.viewport_extent
            }
            _ => self.offset,
        };
        self.offset = self.offset.clamp(0., self.max_scroll());
        if let Some((row_height, row)) = self.declared_row
            && self.first_visible_row(row_height) != row
        {
            cx.tree.layout_needs_rebuild = true;
        }
        if (self.offset - previous).abs() > 0.01 {
            let mut cursor = start;
            for child in children {
                cx.place_child(child, axis.point(cross_start, cursor - self.offset));
                cursor += axis.size(cx.tree.pod(child).size).height + self.style.gap;
            }
        }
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
        cx.paint_children(scene);

        if let Some(bar) = self.scrollbar(cx.rect()) {
            let thumb = corner_shape(bar.thumb, CornerRadii::uniform(3.), 0.);
            let color = resolve_color(cx.theme(), Color::Muted).multiply_alpha(0.5);
            scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &thumb);
        }
        scene.pop_layer();
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        if let Some(label) = &self.aria_label {
            node.role = plico_renderer::SemanticRole::Group;
            node.label = Some(label.clone());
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
                let (_, delta) = self.axis.orient(x, y);
                self.scroll_to(self.offset + delta as f32)
            }
            UiEvent::Pointer(event) => {
                let point = kurbo::Point::new(event.position.x, event.position.y);
                let (_, along) = self.axis.orient(point.x, point.y);
                match event.phase {
                    PointerPhase::Down if event.button == Some(PointerButton::Primary) => {
                        let Some(bar) = self
                            .scrollbar(cx.rect())
                            .filter(|bar| bar.track.contains(point))
                        else {
                            return EventResult::IGNORED;
                        };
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
                            EventResult {
                                handled: true,
                                ..self.scroll_to(self.offset + delta)
                            }
                        }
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
                    PointerPhase::Up | PointerPhase::Cancel if self.drag.take().is_some() => {
                        EventResult::HANDLED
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
    aria_label: Option<String>,
}

impl Scroll {
    impl_box_style_methods!(style);

    /// Change the layout and scrolling axis. The default is vertical.
    pub fn axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub(super) fn fit_content(mut self) -> Self {
        self.fit_content = true;
        self
    }

    /// Set the offset in logical pixels along the scroll axis for this declaration.
    /// The offset is clamped using the resulting content and viewport sizes.
    pub fn scroll_to(mut self, offset: f32) -> Self {
        self.request = offset.is_finite().then_some(ScrollRequest::Offset(offset));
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
        let (_id, response, inner) = ui.container(self, children);
        InnerResponse { inner, response }
    }

    /// Build a window of fixed-height rows from the retained scroll offset.
    #[track_caller]
    pub(super) fn show_virtual(
        self,
        ui: &mut Ui<'_>,
        row_height: f32,
        children: impl FnOnce(&mut Ui<'_>, usize),
    ) {
        ui.container(self, |ui| {
            let scroll = ui
                .current_widget_mut::<ScrollWidget>()
                .expect("mounted scroll");
            let first_visible = scroll.first_visible_row(row_height);
            scroll.declared_row = Some((row_height, first_visible));
            children(ui, first_visible);
        });
    }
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
                content_extent: 0.,
                viewport_extent: 0.,
                pending_scroll: self.request,
                fit_content: self.fit_content,
                aria_label: self.aria_label,
                drag: None,
                declared_row: None,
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
        if widget.style != self.style || widget.fit_content != self.fit_content {
            widget.style = self.style;
            widget.fit_content = self.fit_content;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        widget.aria_label = self.aria_label;
        widget.declared_row = None;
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
        aria_label: None,
    }
}
