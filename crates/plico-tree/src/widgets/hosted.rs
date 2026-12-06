//! Open `plico_tree::Widget` adapter for framework-provided `plico_renderer::Widget`
//! surfaces (such as `plico-terminal` and `plico-editor`), letting them mount directly
//! anywhere in the retained widget tree without a single-slot `SurfaceSource` wrapper.

use std::cell::RefCell;
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;

use kurbo::Affine;
use plico_renderer::{
    MeasureContext, PaintContext, Scene, TextContext, UiEvent, Widget as RendererWidget,
    WidgetAvailableSpace, WidgetChanges, WidgetGeometry, WidgetImeState, style::CornerRadii,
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
    aria_label: Option<String>,
    pub inner: Rc<RefCell<W>>,
    pub style: BoxStyle,
    revision: u64,
    last_size: Size,
    focused: bool,
}

impl<W: RendererWidget + 'static> Drop for HostedWidget<W> {
    fn drop(&mut self) {
        let mut inner = self.inner.borrow_mut();
        if self.focused {
            let _ = inner.focus_changed(false);
        }
        inner.unmount();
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

    fn accepts_text_input(&self) -> bool {
        self.inner.borrow().accepts_text_input()
    }

    fn ime_state(&self) -> Option<WidgetImeState> {
        self.inner.borrow().ime_state()
    }

    fn ime_query_text(&self, range: Range<usize>) -> Option<plico::ImeRangeResult<String>> {
        self.inner.borrow().ime_query_text(range)
    }

    fn ime_query_bounds(&self, range: Range<usize>) -> Option<plico::ImeRangeResult<[f32; 4]>> {
        self.inner.borrow().ime_query_bounds(range)
    }

    fn ime_character_index_for_point(&self, point: plico_renderer::Point) -> Option<usize> {
        self.inner.borrow().ime_character_index_for_point(point)
    }

    fn focus_changed(&mut self, focused: bool) -> DirtyFlags {
        self.focused = focused;
        dirty_flags(self.inner.borrow_mut().focus_changed(focused))
    }

    fn prepare_for_event(&mut self, text: &mut TextContext) -> DirtyFlags {
        dirty_flags(self.inner.borrow_mut().prepare_for_event(text))
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let fallback_w = if constraints.max.width.is_finite() {
            constraints.max.width
        } else {
            400.
        };
        let fallback_h = if constraints.max.height.is_finite() {
            constraints.max.height
        } else {
            300.
        };
        let resolved = self.style.resolve_size(constraints, fallback_w, fallback_h);
        let (w, h) = (resolved.width, resolved.height);
        let scale = cx.device_scale();
        let measured = {
            let mut inner = self.inner.borrow_mut();
            let mut mcx = MeasureContext::new(
                [Some(w), Some(h)],
                [
                    WidgetAvailableSpace::Definite(w),
                    WidgetAvailableSpace::Definite(h),
                ],
                scale,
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
                device_scale: scale,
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
        let scale = cx.device_scale();
        let mut paint = PaintContext::new_clipped_with_radii_at(
            w,
            h,
            radii,
            scale,
            [1., 0., 0., 1., rect.x0, rect.y0],
            cx.text(),
        );
        self.inner.borrow_mut().paint(&mut paint);
        let fragment = paint.finish();
        scene.append_cached_scene(fragment, Affine::translate((rect.x0, rect.y0)));
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let rect = cx.rect();
        let local_event = match event {
            UiEvent::Pointer(ev) => {
                let mut local = *ev;
                local.position.x -= rect.x0;
                local.position.y -= rect.y0;
                UiEvent::Pointer(local)
            }
            UiEvent::Wheel(_) if !self.inner.borrow().accepts_wheel() => {
                return EventResult::IGNORED;
            }
            UiEvent::Wheel(ev) => {
                let mut local = *ev;
                local.position.x -= rect.x0;
                local.position.y -= rect.y0;
                UiEvent::Wheel(local)
            }
            other => other.clone(),
        };
        let res = self.inner.borrow_mut().handle_event(&local_event);
        let changes = res.changes();
        let dirty = dirty_flags(changes);
        EventResult {
            handled: res.is_handled(),
            request_rebuild: changes.intersects(
                WidgetChanges::LAYOUT
                    | WidgetChanges::VALUE
                    | WidgetChanges::SELECTION
                    | WidgetChanges::HOST_VIEW,
            ),
            request_paint: res.is_handled() || res.requests_redraw() || !dirty.is_empty(),
            request_layout: dirty.contains(DirtyFlags::LAYOUT),
            consume_key_text: res.consumes_key_text(),
            clipboard: res.clipboard_request().cloned(),
        }
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        let accessibility = self.inner.borrow().accessibility();
        if let Some(role) = accessibility.role {
            node.role = role;
        }
        node.label = self.aria_label.clone().or(accessibility.label);
        if !accessibility.value_is_sensitive {
            node.value = accessibility.value;
        }
        node.disabled = self.style.disabled || accessibility.disabled.unwrap_or(false);
        node.states.read_only = accessibility.read_only;
        node.states.multiline = accessibility.multiline;
    }

    crate::impl_widget_any!();
}

fn dirty_flags(changes: WidgetChanges) -> DirtyFlags {
    if changes.contains(WidgetChanges::LAYOUT) {
        DirtyFlags::LAYOUT | DirtyFlags::PAINT
    } else if changes.is_empty() {
        DirtyFlags::empty()
    } else {
        DirtyFlags::PAINT
    }
}

/// Owned builder for hosting a framework `plico_renderer::Widget` inside `plico-tree`.
#[must_use = "call .show(ui) to render"]
pub struct Hosted<W: RendererWidget + 'static> {
    aria_label: Option<String>,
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

    /// Override the accessible name supplied by the hosted widget.
    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = Some(label.into());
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
                aria_label: self.aria_label,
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
            {
                let mut inner = widget.inner.borrow_mut();
                if widget.focused {
                    let _ = inner.focus_changed(false);
                }
                inner.unmount();
            }
            widget.inner = self.inner;
            {
                let mut inner = widget.inner.borrow_mut();
                let _ = inner.mounted();
                let _ = inner.visibility_changed(true);
                let _ = inner.focus_changed(widget.focused);
            }
            widget.last_size = Size::ZERO;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.aria_label != self.aria_label {
            widget.aria_label = self.aria_label;
            dirty |= DirtyFlags::ACCESS;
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
        aria_label: None,
        key: None,
        inner: Rc::clone(widget),
        style: BoxStyle::default(),
        revision: 0,
    }
}
