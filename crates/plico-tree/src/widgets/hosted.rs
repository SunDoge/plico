//! Open `plico_tree::Widget` adapter for framework-provided `plico_renderer::Widget`
//! surfaces (such as `plico-terminal` and `plico-editor`), letting them mount directly
//! anywhere in the retained widget tree without a single-slot `SurfaceSource` wrapper.

use std::any::Any;
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use kurbo::Affine;
use plico_renderer::{
    MeasureContext, PaintContext, PointerButton, PointerPhase, Scene, UiEvent,
    Widget as RendererWidget, WidgetAvailableSpace, WidgetGeometry, style::CornerRadii,
};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, FlexDirection},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Response, Size,
        Widget, WidgetSpec,
    },
};

/// Retained bridge hosting a framework `plico_renderer::Widget` inside `plico-tree`.
pub struct HostedWidget<W: RendererWidget + 'static> {
    pub inner: Rc<RefCell<W>>,
    pub style: BoxStyle,
    revision: u64,
    last_size: Size,
    focused: bool,
}

impl<W: RendererWidget + 'static> Drop for HostedWidget<W> {
    fn drop(&mut self) {
        self.inner.borrow_mut().unmount();
    }
}

impl<W: RendererWidget + 'static> Widget for HostedWidget<W> {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn focusable(&self) -> bool {
        self.inner.borrow().accepts_focus()
    }

    fn interactive(&self) -> bool {
        self.inner.borrow().accepts_input()
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let w = match self.style.width {
            crate::Length::Px(v) => v,
            crate::Length::Percent(p) if constraints.max.width.is_finite() => {
                constraints.max.width * (p / 100.)
            }
            _ => {
                if constraints.max.width.is_finite() {
                    constraints.max.width
                } else {
                    400.
                }
            }
        };
        let h = match self.style.height {
            crate::Length::Px(v) => v,
            crate::Length::Percent(p) if constraints.max.height.is_finite() => {
                constraints.max.height * (p / 100.)
            }
            _ => {
                if constraints.max.height.is_finite() {
                    constraints.max.height
                } else {
                    300.
                }
            }
        };
        let measured = {
            let mut inner = self.inner.borrow_mut();
            let mut mcx = MeasureContext::new(
                [Some(w), Some(h)],
                [
                    WidgetAvailableSpace::Definite(w),
                    WidgetAvailableSpace::Definite(h),
                ],
                1.,
                cx.text(),
            );
            inner.measure(&mut mcx)
        };
        let target = match measured {
            Some([mw, mh]) => Size::new(
                if matches!(self.style.width, crate::Length::Auto)
                    && !constraints.max.width.is_finite()
                {
                    mw
                } else {
                    w
                },
                if matches!(self.style.height, crate::Length::Auto)
                    && !constraints.max.height.is_finite()
                {
                    mh
                } else {
                    h
                },
            ),
            None => Size::new(w, h),
        };
        let final_size = constraints.constrain(target);
        if (final_size.width - self.last_size.width).abs() > 0.01
            || (final_size.height - self.last_size.height).abs() > 0.01
        {
            self.last_size = final_size;
            self.inner.borrow_mut().layout_changed(WidgetGeometry {
                content_size: [final_size.width, final_size.height],
                device_scale: 1.,
                local_to_window: [1., 0., 0., 1., 0., 0.],
                window_to_local: [1., 0., 0., 1., 0., 0.],
            });
        }
        final_size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        let rect = cx.rect();
        let w = rect.width() as f32;
        let h = rect.height() as f32;
        if w <= 0. || h <= 0. {
            return;
        }
        let radii = CornerRadii::uniform(self.style.radius);
        let mut paint = PaintContext::new_clipped_with_radii_at(
            w,
            h,
            radii,
            1.,
            [1., 0., 0., 1., rect.x0, rect.y0],
            cx.text(),
        );
        self.inner.borrow_mut().paint(&mut paint);
        let fragment = paint.finish();
        scene.append_cached_scene(fragment, Affine::translate((rect.x0, rect.y0)));
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if let UiEvent::Pointer(ev) = event
            && ev.phase == PointerPhase::Down
            && ev.button == Some(PointerButton::Primary)
            && self.inner.borrow().accepts_focus()
        {
            cx.focus_self();
            if !self.focused {
                self.focused = true;
                self.inner.borrow_mut().focus_changed(true);
            }
        }
        let rect = cx.rect();
        let local_event = match event {
            UiEvent::Pointer(ev) => {
                let mut local = ev.clone();
                local.position.x -= rect.x0;
                local.position.y -= rect.y0;
                UiEvent::Pointer(local)
            }
            UiEvent::Wheel(ev) => {
                let mut local = ev.clone();
                local.position.x -= rect.x0;
                local.position.y -= rect.y0;
                UiEvent::Wheel(local)
            }
            other => other.clone(),
        };
        let res = self.inner.borrow_mut().handle_event(&local_event);
        let changes = res.changes();
        EventResult {
            handled: res.is_handled(),
            request_rebuild: changes.intersects(plico_renderer::WidgetChanges::LAYOUT),
            request_paint: res.is_handled() || res.requests_redraw() || !changes.is_empty(),
            request_layout: changes.intersects(plico_renderer::WidgetChanges::LAYOUT),
            consume_key_text: res.is_handled(),
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Owned builder for hosting a framework `plico_renderer::Widget` inside `plico-tree`.
#[must_use = "call .show(ui) to render"]
pub struct Hosted<W: RendererWidget + 'static> {
    key: Option<Key>,
    inner: Rc<RefCell<W>>,
    style: BoxStyle,
    revision: u64,
}

impl<W: RendererWidget + 'static> Hosted<W> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    /// Bump this revision whenever async updates occur in the hosted widget
    /// so `plico-tree` invalidates its cached scene fragment.
    pub fn revision(mut self, revision: u64) -> Self {
        self.revision = revision;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        let (id, mut resp) = ui.widget(self);
        resp.hovered = ui.is_hovered(id);
        resp.focused = ui.is_focused(id);
        resp
    }
}

impl<W: RendererWidget + 'static> WidgetSpec for Hosted<W> {
    type Widget = HostedWidget<W>;
    type Response = Response;

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        {
            let mut inner = self.inner.borrow_mut();
            let _ = inner.mounted();
            let _ = inner.visibility_changed(true);
        }
        (
            HostedWidget {
                inner: self.inner,
                style: self.style,
                revision: self.revision,
                last_size: Size::ZERO,
                focused: false,
            },
            Response {
                enabled: !self.style.disabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if !Rc::ptr_eq(&widget.inner, &self.inner) {
            widget.inner.borrow_mut().unmount();
            widget.inner = self.inner;
            {
                let mut inner = widget.inner.borrow_mut();
                let _ = inner.mounted();
                let _ = inner.visibility_changed(true);
            }
            widget.last_size = Size::ZERO;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.revision != self.revision {
            widget.revision = self.revision;
            dirty |= DirtyFlags::PAINT;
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

/// Mount a framework-provided `plico_renderer::Widget` (such as `TerminalWidget` or
/// `EditorWidget`) directly inside the `plico-tree` layout.
#[inline]
pub fn hosted<W: RendererWidget + 'static>(widget: &Rc<RefCell<W>>) -> Hosted<W> {
    Hosted {
        key: None,
        inner: Rc::clone(widget),
        style: BoxStyle::default(),
        revision: 0,
    }
}
