//! Owned vertical `scroll()` viewport widget with wheel handling, rounded clip,
//! and overlay scrollbar thumb with retained offset.
//! Track paging (90% of viewport) and the cursor during thumb drag follow
//! MyGO ui/input.go and ui/runtime.go at e577a4d76f94326295a74b8d543c10faebe784f0.

use std::hash::Hash;

use kurbo::{Affine, Rect};
use peniko::Fill;
use plico_renderer::{
    PointerButton, PointerPhase, Scene, UiEvent, corner_shape::corner_shape, style::CornerRadii,
};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, Color, FlexDirection, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, InnerResponse, LayoutCx, PaintCx, Point,
        Response, Size, Widget, WidgetSpec,
    },
};

/// Retained vertical scroll container. Owns `offset_y` so normal scrolling
/// updates layout/paint directly without re-declaring the UI tree.
pub struct ScrollWidget {
    pub style: BoxStyle,
    pub offset_y: f32,
    pub content_height: f32,
    pub viewport_height: f32,
    pending_reveal: Option<(f32, f32)>,
    fit_content: bool,
    aria_label: Option<String>,
    drag: Option<ScrollbarDrag>,
}

struct ScrollbarDrag {
    pointer_y: f64,
    offset: f32,
}

struct ScrollbarGeometry {
    track: Rect,
    thumb: Rect,
    travel: f64,
}

impl ScrollWidget {
    #[inline]
    pub fn max_scroll(&self) -> f32 {
        (self.content_height - self.viewport_height).max(0.)
    }

    #[inline]
    pub fn scrollable_y(&self) -> bool {
        self.max_scroll() > 0.5
    }
    fn scrollbar(&self, rect: Rect) -> Option<ScrollbarGeometry> {
        if !self.scrollable_y() || self.style.disabled || rect.is_zero_area() {
            return None;
        }
        let track = Rect::new((rect.x1 - 12.).max(rect.x0), rect.y0, rect.x1, rect.y1);
        let track_height = (track.height() - 4.).max(0.);
        let ratio = f64::from(self.viewport_height / self.content_height);
        let thumb_height = (ratio * track_height).clamp(24_f64.min(track_height), track_height);
        let travel = track_height - thumb_height;
        let top = track.y0 + 2. + f64::from(self.offset_y / self.max_scroll()) * travel;
        let thumb = Rect::new(rect.x1 - 9., top, rect.x1 - 3., top + thumb_height);
        Some(ScrollbarGeometry {
            track,
            thumb,
            travel,
        })
    }

    /// Reveal just enough to include the focus ring if the control and ring fit.
    /// MyGO ui/scroll.go at e577a4d76f94326295a74b8d543c10faebe784f0.
    pub(crate) fn reveal_focus(&mut self, bounds: Rect, viewport: Rect, ring: f64) -> f64 {
        if !self.scrollable_y() || self.style.disabled {
            return 0.;
        }
        let inner = viewport.inset(-f64::from(self.style.border_width));
        let room = inner.height();
        let ring = ring.min(((room - bounds.height()) * 0.5).max(0.));
        let top = bounds.y0 - ring;
        let bottom = bounds.y1 + ring;
        let adjustment = if top < inner.y0 || bottom - top > room {
            top - inner.y0
        } else {
            (bottom - inner.y1).max(0.)
        };
        let previous = self.offset_y;
        self.scroll_to(previous + adjustment as f32);
        f64::from(self.offset_y - previous)
    }

    fn scroll_to(&mut self, offset: f32) -> EventResult {
        let next = offset.clamp(0., self.max_scroll());
        if (next - self.offset_y).abs() <= 0.01 {
            return EventResult::IGNORED;
        }
        self.offset_y = next;
        EventResult {
            request_paint: true,
            request_layout: true,
            ..EventResult::HANDLED
        }
    }
}

impl Widget for ScrollWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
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
        let mut viewport =
            self.style
                .resolve_size(constraints, constraints.max.width, constraints.max.height);

        let inner_w = (viewport.width - self.style.padding.left - self.style.padding.right).max(0.);
        let children = cx.children();
        let mut y = self.style.padding.top;
        for (i, child) in children.iter().copied().enumerate() {
            if i > 0 {
                y += self.style.gap;
            }
            let sz = cx.layout_child(
                child,
                BoxConstraints::loose(Size::new(inner_w, f32::INFINITY)),
            );
            cx.place_child(
                child,
                Point::new(self.style.padding.left, y - self.offset_y),
            );
            y += sz.height;
        }
        self.content_height = y + self.style.padding.bottom;
        if self.fit_content {
            viewport.height = self
                .content_height
                .clamp(constraints.min.height, viewport.height);
        }
        self.viewport_height = viewport.height;
        let prev_offset = self.offset_y;
        if let Some((top, bottom)) = self.pending_reveal.take() {
            if top < self.offset_y {
                self.offset_y = top;
            } else if bottom > self.offset_y + self.viewport_height {
                self.offset_y = bottom - self.viewport_height;
            }
        }
        let clamped = self.offset_y.clamp(0., self.max_scroll());
        self.offset_y = clamped;
        if (self.offset_y - prev_offset).abs() > 0.01 {
            // Re-place children with updated offset
            let mut cy = self.style.padding.top;
            for (i, child) in children.iter().copied().enumerate() {
                if i > 0 {
                    cy += self.style.gap;
                }
                let sz = cx.tree.pod(child).size;
                cx.place_child(
                    child,
                    Point::new(self.style.padding.left, cy - self.offset_y),
                );
                cy += sz.height;
            }
        }
        viewport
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
            UiEvent::Wheel(event) => self.scroll_to(self.offset_y + event.delta_y as f32),
            UiEvent::Pointer(event) => {
                let y = event.position.y;
                match event.phase {
                    PointerPhase::Down if event.button == Some(PointerButton::Primary) => {
                        let point = kurbo::Point::new(event.position.x, y);
                        let Some(bar) = self
                            .scrollbar(cx.rect())
                            .filter(|bar| bar.track.contains(point))
                        else {
                            return EventResult::IGNORED;
                        };
                        if y >= bar.thumb.y0 && y < bar.thumb.y1 {
                            self.drag = Some(ScrollbarDrag {
                                pointer_y: y,
                                offset: self.offset_y,
                            });
                            EventResult::HANDLED
                        } else {
                            let page = self.viewport_height * 0.9;
                            let delta = if y < bar.thumb.y0 { -page } else { page };
                            EventResult {
                                handled: true,
                                ..self.scroll_to(self.offset_y + delta)
                            }
                        }
                    }
                    PointerPhase::Move if let Some(drag) = &self.drag => {
                        let Some(bar) = self.scrollbar(cx.rect()).filter(|bar| bar.travel > 0.)
                        else {
                            return EventResult::HANDLED;
                        };
                        let delta =
                            (y - drag.pointer_y) / bar.travel * f64::from(self.max_scroll());
                        EventResult {
                            handled: true,
                            ..self.scroll_to(drag.offset + delta as f32)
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

/// Owned vertical scroll container builder.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Scroll {
    key: Option<Key>,
    style: BoxStyle,
    reveal: Option<(f32, f32)>,
    fit_content: bool,
    aria_label: Option<String>,
}

impl Scroll {
    impl_box_style_methods!(style);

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

    /// Scroll the viewport so the vertical band `[top, bottom]` is visible.
    pub fn reveal_range(mut self, range: Option<(f32, f32)>) -> Self {
        self.reveal = range;
        self
    }

    /// Scroll the viewport so row `index` (with fixed height `row_height`) is visible.
    pub fn reveal_row(mut self, index: Option<usize>, row_height: f32) -> Self {
        self.reveal = index.map(|i| {
            let top = i as f32 * row_height;
            (top, top + row_height)
        });
        self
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
                offset_y: 0.,
                content_height: 0.,
                viewport_height: 0.,
                pending_reveal: self.reveal,
                fit_content: self.fit_content,
                aria_label: self.aria_label,
                drag: None,
            },
            Response {
                enabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style || widget.fit_content != self.fit_content {
            widget.style = self.style;
            widget.fit_content = self.fit_content;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        widget.aria_label = self.aria_label;
        if self.style.disabled {
            widget.drag = None;
        }
        if let Some(range) = self.reveal {
            widget.pending_reveal = Some(range);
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

/// Declare a bounded vertical scroll container.
#[inline]
pub fn scroll() -> Scroll {
    Scroll {
        key: None,
        style: BoxStyle::default(),
        reveal: None,
        fit_content: false,
        aria_label: None,
    }
}
