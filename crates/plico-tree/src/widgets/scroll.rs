//! Owned vertical `scroll()` viewport widget with wheel handling, rounded clip,
//! and overlay scrollbar thumb (retained offset — scrolling never re-runs `show()`!).

use std::any::Any;
use std::hash::Hash;

use kurbo::{Affine, Rect};
use peniko::Fill;
use plico_renderer::{
    Scene, UiEvent, WHEEL_LINE_DELTA, WheelDeltaMode, corner_shape::corner_shape,
    style::CornerRadii,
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
}

impl Widget for ScrollWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn interactive(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let vw = match self.style.width {
            crate::Length::Px(v) => v,
            crate::Length::Percent(p) if constraints.max.width.is_finite() => {
                constraints.max.width * (p / 100.)
            }
            _ => constraints.max.width,
        };
        let vh = match self.style.height {
            crate::Length::Px(v) => v,
            crate::Length::Percent(p) if constraints.max.height.is_finite() => {
                constraints.max.height * (p / 100.)
            }
            _ => constraints.max.height,
        };
        let viewport = constraints.constrain(Size::new(vw, vh));
        self.viewport_height = viewport.height;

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

        // Overlay scrollbar thumb when content overflows
        let max_s = self.max_scroll();
        if max_s > 0.5 && self.content_height > 0. {
            let rect = cx.rect();
            let track_h = (rect.height() - 4.).max(1.);
            let thumb_h =
                ((self.viewport_height / self.content_height) as f64 * track_h).clamp(24., track_h);
            let frac = f64::from(self.offset_y / max_s);
            let thumb_y = rect.y0 + 2. + frac * (track_h - thumb_h);
            let thumb_rect = Rect::new(rect.x1 - 9., thumb_y, rect.x1 - 3., thumb_y + thumb_h);
            let thumb_shape = corner_shape(thumb_rect, CornerRadii::uniform(3.), 0.);
            let mut color = resolve_color(cx.theme(), Color::Muted);
            color = color.multiply_alpha(0.5);
            scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &thumb_shape);
        }
        scene.pop_layer();
    }

    fn on_event(&mut self, _cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if let UiEvent::Wheel(ev) = event {
            let dy = match ev.delta_mode {
                WheelDeltaMode::Pixel => ev.delta_y as f32,
                WheelDeltaMode::Line => (ev.delta_y * f64::from(WHEEL_LINE_DELTA)) as f32,
            };
            let next = (self.offset_y + dy).clamp(0., self.max_scroll());
            if (next - self.offset_y).abs() > 0.01 {
                self.offset_y = next;
                // Scroll updates layout positions & paint directly — NO show() rebuild needed!
                return EventResult {
                    handled: true,
                    request_rebuild: false,
                    request_paint: true,
                    request_layout: true,
                    consume_key_text: false,
                };
            }
        }
        EventResult::IGNORED
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Owned vertical scroll container builder.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Scroll {
    key: Option<Key>,
    style: BoxStyle,
    reveal: Option<(f32, f32)>,
}

impl Scroll {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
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
            },
            Response {
                enabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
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
    }
}
