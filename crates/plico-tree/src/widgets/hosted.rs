//! Open `plico_tree::Widget` adapter for framework-provided `plico_renderer::Widget`
//! surfaces (such as `plico-terminal` and `plico-editor`), letting them mount directly
//! anywhere in the retained widget tree without a single-slot `SurfaceSource` wrapper.

use std::cell::{Cell, RefCell};
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use kurbo::{Affine, Rect};
use plico_renderer::{
    MeasureContext, PaintContext, Scene, TextContext, UiEvent, Widget as RendererWidget,
    WidgetAvailableSpace, WidgetChanges, WidgetGeometry, WidgetImeState, style::CornerRadii,
};

use crate::{
    NodeId, impl_box_style_methods,
    key::Key,
    style::BoxStyle,
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Response, Size,
        Widget, WidgetSpec,
    },
};

type LayoutObserver = Box<dyn Fn(&dyn Fn(NodeId) -> Option<Rect>) -> WidgetChanges>;

/// Retained bridge hosting a framework `plico_renderer::Widget` inside `plico-tree`.
pub struct HostedWidget<W: RendererWidget + 'static> {
    aria_label: Option<String>,
    pub inner: Rc<RefCell<W>>,
    pub style: BoxStyle,
    revision: u64,
    geometry: Option<WidgetGeometry>,
    frame_time: crate::FrameTime,
    instance: u64,
    // The native accessibility tree uses the exposed revision to identify text runs.
    semantic_revision: Cell<Option<(u64, u64)>>,
    services_installed: bool,
    // Capture the timer after paint so repeated host polls cannot move it forward.
    animation_deadline: Cell<Option<web_time::Instant>>,
    rebuild_on_focus: bool,
    observe_layout: Option<LayoutObserver>,
    focused: bool,
}

static NEXT_SEMANTIC_REVISION: AtomicU32 = AtomicU32::new(1);

impl<W: RendererWidget + 'static> HostedWidget<W> {
    fn expose_text_revision(&self, original: u64) -> u64 {
        if let Some((previous, exposed)) = self.semantic_revision.get()
            && previous == original
        {
            return exposed;
        }
        let exposed = u64::from(NEXT_SEMANTIC_REVISION.fetch_add(1, Ordering::Relaxed));
        self.semantic_revision.set(Some((original, exposed)));
        exposed
    }

    fn original_text_revision(&self, exposed: u64) -> Option<u64> {
        let (original, current) = self.semantic_revision.get()?;
        (current == exposed).then_some(original)
    }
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
    crate::widget::impl_taffy_box_style!(Column);

    fn focusable(&self) -> bool {
        self.inner.borrow().accepts_focus()
    }

    fn interactive(&self) -> bool {
        self.inner.borrow().accepts_input()
    }

    fn pointer_hit_test(&self, point: kurbo::Point) -> bool {
        self.inner.borrow().pointer_hit_test(plico_renderer::Point {
            x: point.x,
            y: point.y,
        })
    }

    fn accepts_wheel(&self) -> bool {
        let inner = self.inner.borrow();
        inner.accepts_input() && inner.accepts_wheel()
    }

    fn accepts_text_input(&self) -> bool {
        self.inner.borrow().accepts_text_input()
    }

    fn ime_composing(&self) -> bool {
        self.inner
            .borrow()
            .ime_state()
            .is_some_and(|state| state.marked_range_utf16.is_some())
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

    fn rebuild_on_focus(&self) -> bool {
        self.rebuild_on_focus
    }

    fn focus_changed(&mut self, focused: bool) -> DirtyFlags {
        self.focused = focused;
        dirty_flags(self.inner.borrow_mut().focus_changed(focused))
    }

    fn prepare_for_event(&mut self, text: &mut TextContext) -> DirtyFlags {
        dirty_flags(self.inner.borrow_mut().prepare_for_event(text))
    }

    fn install_host_services(
        &mut self,
        gpu: Option<plico_renderer::source::GpuContext>,
        wake: Option<plico_renderer::WakeCallback>,
        clicks: plico_renderer::MultiClickSettings,
    ) {
        let mut inner = self.inner.borrow_mut();
        inner.set_gpu_context(gpu);
        if let Some(wake) = wake {
            inner.set_wake_callback(wake);
        }
        inner.set_multi_click_settings(clicks);
        self.services_installed = true;
    }

    fn sync_hosted_geometry(&mut self, geometry: WidgetGeometry, time: crate::FrameTime) {
        let mut inner = self.inner.borrow_mut();
        inner.set_frame_time(time);
        self.frame_time = time;
        if self.geometry != Some(geometry) {
            self.geometry = Some(geometry);
            inner.layout_changed(geometry);
        }
    }

    fn hosted_layout_feedback(
        &mut self,
        text: &mut TextContext,
        rect: &dyn Fn(NodeId) -> Option<Rect>,
    ) -> WidgetChanges {
        let changes = self
            .observe_layout
            .as_ref()
            .map_or_else(WidgetChanges::empty, |observe| observe(rect));
        changes | self.inner.borrow_mut().layout_feedback(text)
    }

    fn poll_hosted(&mut self) -> WidgetChanges {
        self.inner.borrow_mut().poll_async_changes()
    }

    fn hosted_animation_deadline(&self) -> Option<web_time::Instant> {
        self.animation_deadline.get()
    }

    fn take_due_hosted_frame(&self, now: web_time::Instant) -> bool {
        if self
            .animation_deadline
            .get()
            .is_some_and(|deadline| deadline <= now)
        {
            self.animation_deadline.set(None);
            true
        } else {
            false
        }
    }

    fn take_hosted_effect(&mut self) -> Option<(u64, plico_renderer::EffectRequest)> {
        Some((self.instance, self.inner.borrow_mut().take_effect()?))
    }

    fn complete_hosted_effect(
        &mut self,
        instance: u64,
        completion: plico_renderer::EffectCompletion,
    ) {
        if self.instance == instance {
            self.inner.borrow_mut().complete_effect(completion);
        }
    }

    fn prepare_for_key_event(&mut self, text: &mut TextContext, key: &plico_renderer::KeyEvent) {
        self.inner.borrow_mut().prepare_for_key_event(text, key);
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
        constraints.constrain(target)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        let rect = cx.rect();
        let w = rect.width() as f32;
        let h = rect.height() as f32;
        if w <= 0. || h <= 0. {
            self.animation_deadline.set(None);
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
        let mut inner = self.inner.borrow_mut();
        inner.paint(&mut paint);
        self.animation_deadline.set(inner.animation_deadline());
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
        let res = {
            let mut inner = self.inner.borrow_mut();
            if self.frame_time.now != cx.now() {
                self.frame_time.now = cx.now();
                inner.set_frame_time(self.frame_time);
            }
            inner.handle_event(&local_event)
        };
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

    fn semantic_text(
        &self,
        cx: &crate::AccessCx<'_>,
    ) -> Option<plico_renderer::platform::accessibility::SemanticText> {
        let inner = self.inner.borrow();
        if inner.accessibility().value_is_sensitive {
            return None;
        }
        let mut text = inner.accessible_text()?;
        text.origin = [cx.rect.x0 as f32, cx.rect.y0 as f32];
        text.revision = self.expose_text_revision(text.revision);
        Some(text)
    }

    fn set_text_selection(&mut self, revision: u64, selection: [usize; 2]) -> EventResult {
        if self
            .original_text_revision(revision)
            .is_some_and(|original| {
                self.inner
                    .borrow_mut()
                    .set_accessible_text_selection(original, selection)
            })
        {
            EventResult::REBUILD
        } else {
            EventResult::IGNORED
        }
    }

    fn activate_text_link(&mut self, revision: u64, start: usize) -> EventResult {
        if self
            .original_text_revision(revision)
            .is_some_and(|original| {
                self.inner
                    .borrow_mut()
                    .activate_accessible_text_link(original, start)
            })
        {
            EventResult::REBUILD
        } else {
            EventResult::IGNORED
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
    request_focus: bool,
    freeze_size: bool,
    rebuild_on_focus: bool,
    observe_layout: Option<LayoutObserver>,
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

    /// Re-declare surrounding UI when the hosted control gains or loses focus.
    pub fn rebuild_on_focus(mut self, enabled: bool) -> Self {
        self.rebuild_on_focus = enabled;
        self
    }

    /// Keep the last laid-out dimensions during a parent transition. Use
    /// a clipping parent to reveal the surface without reflowing its content.
    /// Explicit min/max constraints still apply.
    pub fn freeze_size(mut self, freeze: bool) -> Self {
        self.freeze_size = freeze;
        self
    }

    /// Focus the hosted widget once its declaration is reconciled.
    pub fn request_focus(mut self, request: bool) -> Self {
        self.request_focus = request;
        self
    }

    /// Update external layout data using the current window-space geometry of retained nodes.
    /// Report whether the observed geometry requires repaint or an enclosing view update.
    pub fn observe_layout(
        mut self,
        observe: impl Fn(&dyn Fn(NodeId) -> Option<Rect>) -> WidgetChanges + 'static,
    ) -> Self {
        self.observe_layout = Some(Box::new(observe));
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        let request = self.request_focus;
        {
            let mut inner = self.inner.borrow_mut();
            if inner.has_text_edit_menu() {
                let labels = plico::TextEditMenuLabels::localized(ui.localizer());
                let rtl = ui.env::<plico::Direction>() == Some(&plico::Direction::Rtl);
                inner.set_text_edit_menu(&labels, rtl);
            }
        }
        let (id, mut resp) = ui.widget(self);
        if let Some(widget) = ui
            .tree
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<HostedWidget<W>>())
            && !widget.services_installed
        {
            ui.tree.register_hosted(id);
            ui.tree.install_host_services_for(id);
        }
        if request {
            ui.request_focus(id);
        }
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
                geometry: None,
                frame_time: crate::FrameTime::default(),
                instance: 0,
                semantic_revision: Cell::new(None),
                services_installed: false,
                animation_deadline: Cell::new(None),
                rebuild_on_focus: self.rebuild_on_focus,
                observe_layout: self.observe_layout,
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
        widget.rebuild_on_focus = self.rebuild_on_focus;
        widget.observe_layout = self.observe_layout;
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
            widget.geometry = None;
            widget.animation_deadline.set(None);
            widget.semantic_revision.set(None);
            widget.instance = widget.instance.wrapping_add(1);
            widget.services_installed = false;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        let mut style = self.style;
        if self.freeze_size
            && let Some([width, height]) = widget.geometry.map(|g| g.content_size)
            && width > 0.
            && height > 0.
        {
            style.width = width.into();
            style.height = height.into();
            style.grow = 0.;
            style.shrink = 0.;
        }
        dirty |= widget.style.update(style);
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
        request_focus: false,
        freeze_size: false,
        rebuild_on_focus: false,
        observe_layout: None,
    }
}
