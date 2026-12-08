//! Pointer drag areas, drag-and-drop task boards, and spring-backed draggable handles.

use std::{cell::RefCell, collections::VecDeque, hash::Hash, rc::Rc, time::Duration};

use crate::native_drag_source::DragTransfer;
use plico::{
    Animation, CursorStyle, DragBounds, Modifiers, NativeDragOptions, NativeDragResponse,
    ValueChannel, transfer::Data,
};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent,
};

use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, Key, LayoutCx, NodeId, PaintCx,
    Size, Ui, Widget, WidgetSpec,
    style::{BoxStyle, FlexDirection},
};

fn apply_drag_bounds(bounds: DragBounds, raw: f32, [lo, hi]: [f32; 2]) -> f32 {
    let clamped = raw.clamp(lo, hi);
    let over = raw - clamped;
    if let DragBounds::Elastic(size) = bounds
        && size > 0.
    {
        return clamped + over.signum() * size * (1. - 1. / (over.abs() * 0.55 / size + 1.));
    }
    clamped
}

// ---------------------------------------------------------------------------
// 1. Simple bounded drag area
// ---------------------------------------------------------------------------

pub struct DragAreaWidget {
    label: String,
    pointer: Option<plico_renderer::PointerId>,
    ended: Option<DragEnd>,
    started: Option<Modifiers>,
    activate_on_click: bool,
    switch_state: Option<bool>,
    moved: bool,
    clicked: bool,
    last_pos: (f64, f64),
    pending_delta: (f64, f64),
    style: BoxStyle,
    taffy_layout: super::flex::TaffyLayout,
    native: Option<Box<DragTransfer>>,
}

impl DragAreaWidget {
    pub(crate) fn native_transfer(&self) -> Option<&DragTransfer> {
        self.native.as_deref().filter(|_| !self.style.disabled)
    }

    fn record_position(&mut self, position: plico_renderer::Point) {
        self.moved |= (position.x, position.y) != self.last_pos;
        self.pending_delta.0 += position.x - self.last_pos.0;
        self.pending_delta.1 += position.y - self.last_pos.1;
        self.last_pos = (position.x, position.y);
    }
}

impl Widget for DragAreaWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.style.to_taffy_flex(FlexDirection::Column);
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut style = self.style;
        if self.focusable() && cx.focused() && cx.tree.focus_visible {
            style.border_width = style.border_width.max(1.);
            style.border_color = Some(crate::Color::Focus);
        }
        cx.paint_box(scene, &style);
        cx.paint_box_children(scene, &style);
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn focusable(&self) -> bool {
        self.activate_on_click && !self.style.disabled
    }

    fn activate(&mut self) -> EventResult {
        if !self.focusable() {
            return EventResult::IGNORED;
        }
        self.clicked = true;
        EventResult::REBUILD
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        Some(if self.pointer.is_some() {
            CursorStyle::Grabbing
        } else {
            CursorStyle::Grab
        })
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            if let UiEvent::Key(key) = event
                && cx.focused()
                && key.phase == KeyPhase::Down
                && key.modifiers.is_empty()
                && matches!(key.key.as_str(), "Enter" | " ")
            {
                return self.activate();
            }
            return EventResult::IGNORED;
        };
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        let touch = ev.properties.pointer_type == plico_renderer::PointerType::Touch;
        let primary = ev.button == Some(PointerButton::Primary) || (touch && ev.properties.primary);
        if ev.phase == PointerPhase::Down && primary && self.pointer.is_none() {
            self.pointer = Some(ev.properties.id);
            self.started = Some(ev.modifiers);
            self.moved = false;
            self.last_pos = (ev.position.x, ev.position.y);
            return EventResult::REBUILD;
        }
        if self.pointer != Some(ev.properties.id) {
            return EventResult::IGNORED;
        }
        match ev.phase {
            PointerPhase::Move => self.record_position(ev.position),
            PointerPhase::Up if primary => {
                self.record_position(ev.position);
                self.pointer = None;
                self.ended = Some(DragEnd::Released);
                self.clicked |= self.activate_on_click
                    && !self.moved
                    && cx.rect().contains((ev.position.x, ev.position.y));
            }
            PointerPhase::Leave if self.switch_state.is_some() => {
                self.pointer = None;
                self.ended = Some(DragEnd::Cancelled);
            }
            PointerPhase::Cancel => {
                self.pointer = None;
                self.ended = Some(DragEnd::Cancelled);
            }
            _ => return EventResult::IGNORED,
        }
        EventResult::REBUILD
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = if let Some(checked) = self.switch_state {
            node.states.checked = Some(if checked {
                plico_renderer::SemanticToggleState::On
            } else {
                plico_renderer::SemanticToggleState::Off
            });
            SemanticRole::Switch
        } else if self.activate_on_click {
            SemanticRole::Button
        } else {
            SemanticRole::Group
        };
        node.label = Some(self.label.clone());
        node.disabled = self.style.disabled;
    }

    crate::impl_widget_any!();
}

/// An interactive container that reports pointer drag motion.
pub struct DragArea {
    label: String,
    activate_on_click: bool,
    switch_state: Option<bool>,
    style: BoxStyle,
    native: Option<Box<DragTransfer>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragEnd {
    Released,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragAreaResponse {
    /// Incremental logical pixels since the previous declaration.
    pub delta: (f64, f64),
    pub pressed: bool,
    /// Modifiers when the primary pointer pressed this area since the last declaration.
    pub started: Option<Modifiers>,
    /// The area was clicked without dragging, or activated by keyboard or accessibility.
    pub clicked: bool,
    pub ended: Option<DragEnd>,
}

/// A drag area that offers a transfer to the desktop.
#[must_use = "call .show(ui, ...) to declare the system drag source"]
pub struct NativeDragArea(DragArea);

impl NativeDragArea {
    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>, NativeDragResponse) -> R,
    ) -> R {
        let (id, _) = ui.widget(self.0);
        let response = NativeDragResponse {
            dragging: ui.tree.native_drags.dragging(id),
            outcome: ui.tree.native_drags.take_outcome(id),
        };
        ui.with_parent(id, |ui| children(ui, response))
    }
}

impl DragArea {
    /// Offer a system drag once the primary pointer moves past the drag threshold.
    /// Transfer providers are snapshotted at gesture start and read by the destination.
    pub fn native_drag(mut self, data: Data, options: NativeDragOptions<'_>) -> NativeDragArea {
        self.native = Some(Box::new(DragTransfer::new(data, options)));
        NativeDragArea(self)
    }

    crate::impl_box_style_methods!(style);

    /// Make this area a focusable button in addition to a drag target.
    pub fn activate_on_click(mut self) -> Self {
        self.activate_on_click = true;
        self
    }

    pub(super) fn with_switch_state(mut self, checked: bool) -> Self {
        self.activate_on_click = true;
        self.switch_state = Some(checked);
        self
    }

    pub(super) fn show_with_response(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>, DragAreaResponse),
    ) {
        let (id, response) = ui.widget(self);
        ui.with_parent(id, |ui| children(ui, response));
    }

    pub fn show(self, ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>)) -> DragAreaResponse {
        let (_, response, ()) = ui.container(self, children);
        response
    }
}

pub fn drag_area(label: impl Into<String>) -> DragArea {
    DragArea {
        label: label.into(),
        activate_on_click: false,
        switch_state: None,
        native: None,
        style: BoxStyle::default(),
    }
}

impl WidgetSpec for DragArea {
    type Widget = DragAreaWidget;
    type Response = DragAreaResponse;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            DragAreaWidget {
                label: self.label,
                pointer: None,
                ended: None,
                started: None,
                activate_on_click: self.activate_on_click,
                switch_state: self.switch_state,
                moved: false,
                clicked: false,
                last_pos: (0., 0.),
                pending_delta: (0., 0.),
                style: self.style,
                taffy_layout: super::flex::TaffyLayout::default(),
                native: self.native,
            },
            DragAreaResponse::default(),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        widget.native = self.native;
        if widget.activate_on_click != self.activate_on_click
            || widget.switch_state != self.switch_state
        {
            widget.activate_on_click = self.activate_on_click;
            widget.switch_state = self.switch_state;
            dirty |= DirtyFlags::ACCESS;
        }
        (
            dirty,
            DragAreaResponse {
                delta: std::mem::take(&mut widget.pending_delta),
                pressed: widget.pointer.is_some(),
                started: widget.started.take(),
                clicked: std::mem::take(&mut widget.clicked) && !widget.style.disabled,
                ended: widget.ended.take(),
            },
        )
    }
}

// ---------------------------------------------------------------------------
// 2. Typed drag-and-drop (drag_drop_scope / drop_target / drag_source)
// ---------------------------------------------------------------------------

struct DragDropState<T: Copy + 'static> {
    active: Option<(T, (f64, f64))>,
    dropped: Option<(T, (f64, f64))>,
}

impl<T: Copy + 'static> Default for DragDropState<T> {
    fn default() -> Self {
        Self {
            active: None,
            dropped: None,
        }
    }
}

#[derive(Clone)]
struct DragDropScope<T: Copy + 'static> {
    state: Rc<RefCell<DragDropState<T>>>,
}

/// Result reported to a [`drop_target`] container.
#[derive(Clone, Copy, Debug)]
pub struct DropTargetResponse<T> {
    pub over: Option<T>,
    pub dropped: Option<T>,
}

/// Provide a typed drag-and-drop coordination scope for descendant sources and targets.

pub fn drag_drop_scope<T: Copy + 'static, R>(
    ui: &mut Ui<'_>,
    body: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    ui.local(
        || Rc::new(RefCell::new(DragDropState::<T>::default())),
        |state, ui| {
            let result = ui.provide(
                DragDropScope {
                    state: Rc::clone(state),
                },
                body,
            );
            state.borrow_mut().dropped = None;
            result
        },
    )
}

/// Query whether a dragged `T` is hovering over or dropped onto `node_id`.
pub fn drop_target_for<T: Copy + 'static>(ui: &Ui<'_>, node_id: NodeId) -> DropTargetResponse<T> {
    let Some(scope) = ui.env::<DragDropScope<T>>() else {
        return DropTargetResponse {
            over: None,
            dropped: None,
        };
    };
    let Some(rect) = ui.rect_of(node_id) else {
        return DropTargetResponse {
            over: None,
            dropped: None,
        };
    };
    let s = scope.state.borrow();
    let over = s
        .active
        .and_then(|(payload, (x, y))| rect.contains((x, y)).then_some(payload));
    let dropped = s
        .dropped
        .and_then(|(payload, (x, y))| rect.contains((x, y)).then_some(payload));
    DropTargetResponse { over, dropped }
}

struct DragSourceWidget<T: Copy + 'static> {
    payload: T,
    scope: Option<Rc<RefCell<DragDropState<T>>>>,
    dragging: bool,
    style: BoxStyle,
    taffy_layout: super::flex::TaffyLayout,
}

impl<T: Copy + 'static> Widget for DragSourceWidget<T> {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.style.to_taffy_flex(FlexDirection::Row);
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_children(scene);
    }

    fn focusable(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        Some(self.style.cursor.unwrap_or(CursorStyle::Pointer))
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let Some(scope) = &self.scope else {
            return EventResult::IGNORED;
        };
        match event {
            UiEvent::Pointer(ev) => match ev.phase {
                PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                    cx.focus_self();
                    self.dragging = true;
                    scope.borrow_mut().active =
                        Some((self.payload, (ev.position.x, ev.position.y)));
                    EventResult::REBUILD
                }
                PointerPhase::Move if self.dragging => {
                    scope.borrow_mut().active =
                        Some((self.payload, (ev.position.x, ev.position.y)));
                    EventResult::REBUILD
                }
                PointerPhase::Up if self.dragging => {
                    self.dragging = false;
                    let mut s = scope.borrow_mut();
                    if s.active.take().is_some() {
                        s.dropped = Some((self.payload, (ev.position.x, ev.position.y)));
                    }
                    EventResult::REBUILD
                }
                PointerPhase::Cancel if self.dragging => {
                    self.dragging = false;
                    scope.borrow_mut().active = None;
                    EventResult::REBUILD
                }
                _ => EventResult::IGNORED,
            },
            UiEvent::Key(ev)
                if self.dragging && ev.phase == KeyPhase::Down && ev.key == "Escape" =>
            {
                self.dragging = false;
                scope.borrow_mut().active = None;
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    crate::impl_widget_any!();
}

struct DragSourceSpec<T: Copy + 'static> {
    key: Option<Key>,
    payload: T,
    scope: Option<Rc<RefCell<DragDropState<T>>>>,
    style: BoxStyle,
}

impl<T: Copy + 'static> WidgetSpec for DragSourceSpec<T> {
    type Widget = DragSourceWidget<T>;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            DragSourceWidget {
                payload: self.payload,
                scope: self.scope,
                dragging: false,
                style: self.style,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        widget.payload = self.payload;
        widget.scope = self.scope;
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

/// Draggable row container emitting a typed `T` payload into the nearest [`drag_drop_scope`].
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct DragSource<T: Copy + 'static> {
    key: Option<Key>,
    payload: T,
    style: BoxStyle,
}

pub fn drag_source<T: Copy + 'static>(payload: T) -> DragSource<T> {
    DragSource {
        key: None,
        payload,
        style: BoxStyle::default(),
    }
}

impl<T: Copy + 'static> DragSource<T> {
    crate::impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn cursor(mut self, cursor: CursorStyle) -> Self {
        self.style.cursor = Some(cursor);
        self
    }

    pub fn show(self, ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>)) {
        let scope = ui.env::<DragDropScope<T>>().map(|s| Rc::clone(&s.state));
        let _ = ui.container(
            DragSourceSpec {
                key: self.key,
                payload: self.payload,
                scope,
                style: self.style,
            },
            children,
        );
    }
}

// ---------------------------------------------------------------------------
// 3. Spring-backed 1D/2D draggable handles (draggable_surface)
// ---------------------------------------------------------------------------

const DRAG_THRESHOLD: f64 = 6.;

#[derive(Clone, Copy)]
struct PointerSample {
    pos: [f64; 2],
    at: Duration,
}

#[derive(Clone, Copy)]
enum DragRelease {
    Up { velocity: [f32; 2] },
    Cancel,
}

struct SpringDragWidget {
    label: String,
    horizontal: bool,
    vertical: bool,
    pressed: bool,
    dragged: bool,
    start_pos: [f64; 2],
    current_delta: [f32; 2],
    samples: VecDeque<PointerSample>,
    pending_release: Option<DragRelease>,
    style: BoxStyle,
    presentation: crate::Presentation,
    taffy_layout: super::flex::TaffyLayout,
}

impl SpringDragWidget {
    fn compute_velocity(&self, now: Duration) -> [f32; 2] {
        let Some(last) = self.samples.back().copied() else {
            return [0., 0.];
        };
        // If held stationary before release (> 60ms), velocity is zero.
        if now.saturating_sub(last.at) > Duration::from_millis(60) {
            return [0., 0.];
        }
        let cutoff = now.saturating_sub(Duration::from_millis(100));
        let first = self
            .samples
            .iter()
            .copied()
            .find(|s| s.at >= cutoff)
            .unwrap_or(last);
        let dt = last.at.saturating_sub(first.at).as_secs_f64();
        if dt < 0.001 {
            return [0., 0.];
        }
        [
            ((last.pos[0] - first.pos[0]) / dt) as f32,
            ((last.pos[1] - first.pos[1]) / dt) as f32,
        ]
    }
}

impl Widget for SpringDragWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.style.to_taffy_flex(FlexDirection::Column);
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_children(scene);
    }

    fn presentation(&self) -> crate::Presentation {
        self.presentation
    }

    fn interactive(&self) -> bool {
        true
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        Some(if self.dragged {
            CursorStyle::Grabbing
        } else {
            CursorStyle::Grab
        })
    }

    fn captured_cursor(&self) -> Option<CursorStyle> {
        Some(if self.dragged {
            CursorStyle::Grabbing
        } else {
            CursorStyle::Grab
        })
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        let pos = [ev.position.x, ev.position.y];
        match ev.phase {
            PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                self.pressed = true;
                self.dragged = false;
                self.start_pos = pos;
                self.current_delta = [0., 0.];
                self.samples.clear();
                self.samples.push_back(PointerSample { pos, at: cx.now() });
                self.pending_release = None;
                EventResult::REBUILD
            }
            PointerPhase::Move if self.pressed => {
                let dx = if self.horizontal {
                    pos[0] - self.start_pos[0]
                } else {
                    0.
                };
                let dy = if self.vertical {
                    pos[1] - self.start_pos[1]
                } else {
                    0.
                };
                if !self.dragged && dx.hypot(dy) >= DRAG_THRESHOLD {
                    self.dragged = true;
                }
                if self.dragged {
                    self.current_delta = [dx as f32, dy as f32];
                }
                self.samples.push_back(PointerSample { pos, at: cx.now() });
                while self.samples.len() > 8 {
                    self.samples.pop_front();
                }
                EventResult::REBUILD
            }
            PointerPhase::Up if self.pressed => {
                self.pressed = false;
                let velocity = if self.dragged {
                    self.compute_velocity(cx.now())
                } else {
                    [0., 0.]
                };
                self.dragged = false;
                self.pending_release = Some(DragRelease::Up { velocity });
                EventResult::REBUILD
            }
            PointerPhase::Cancel if self.pressed => {
                self.pressed = false;
                self.dragged = false;
                self.pending_release = Some(DragRelease::Cancel);
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}

struct SpringDragStatus {
    pressed: bool,
    dragged: bool,
    delta: [f32; 2],
    release: Option<DragRelease>,
}

struct SpringDragSpec {
    label: String,
    horizontal: bool,
    vertical: bool,
    style: BoxStyle,
    presentation: crate::Presentation,
}

impl WidgetSpec for SpringDragSpec {
    type Widget = SpringDragWidget;
    type Response = SpringDragStatus;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SpringDragWidget {
                label: self.label,
                horizontal: self.horizontal,
                vertical: self.vertical,
                pressed: false,
                dragged: false,
                start_pos: [0., 0.],
                current_delta: [0., 0.],
                samples: VecDeque::new(),
                pending_release: None,
                style: self.style,
                presentation: self.presentation,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            SpringDragStatus {
                pressed: false,
                dragged: false,
                delta: [0., 0.],
                release: None,
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.presentation != self.presentation {
            widget.presentation = self.presentation;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        let status = SpringDragStatus {
            pressed: widget.pressed,
            dragged: widget.dragged,
            delta: widget.current_delta,
            release: widget.pending_release.take(),
        };
        (dirty, status)
    }
}

/// Retained spring-driven drag controller for 1D or 2D handles in `plico-tree`.
pub struct SpringDragState {
    channels: [ValueChannel; 2],
    shown: [f32; 2],
    press_origin: Option<[f32; 2]>,
    was_dragged: bool,
    initialized: bool,
}

impl Default for SpringDragState {
    fn default() -> Self {
        Self {
            channels: [
                ValueChannel::new(0., Duration::ZERO),
                ValueChannel::new(0., Duration::ZERO),
            ],
            shown: [0., 0.],
            press_origin: None,
            was_dragged: false,
            initialized: false,
        }
    }
}

impl SpringDragState {
    pub fn shown(&self) -> [f32; 2] {
        self.shown
    }

    pub fn dragging(&self) -> bool {
        self.was_dragged
    }
}

/// Owned spring-draggable container supporting elastic bounds, velocity projection,
/// snap points, and cancellation recovery.
#[must_use = "call .show(...) to render"]
pub struct DraggableBox {
    label: String,
    horizontal: bool,
    vertical: bool,
    animation: Animation,
    limits: [[f32; 2]; 2],
    bounds: [DragBounds; 2],
    scale: f32,
    style: BoxStyle,
}

pub fn draggable_box(label: impl Into<String>) -> DraggableBox {
    DraggableBox {
        label: label.into(),
        horizontal: true,
        vertical: true,
        animation: Animation::SMOOTH,
        limits: [[0., 0.], [0., 0.]],
        bounds: [DragBounds::Rigid, DragBounds::Rigid],
        scale: 1.,
        style: BoxStyle::default(),
    }
}

impl DraggableBox {
    crate::impl_box_style_methods!(style);

    pub fn horizontal_only(mut self) -> Self {
        self.horizontal = true;
        self.vertical = false;
        self
    }

    pub fn animation(mut self, animation: Animation) -> Self {
        self.animation = animation;
        self
    }

    pub fn limits(mut self, x: [f32; 2], y: [f32; 2]) -> Self {
        self.limits = [x, y];
        self
    }

    pub fn bounds(mut self, x: DragBounds, y: DragBounds) -> Self {
        self.bounds = [x, y];
        self
    }

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub fn show(
        self,
        ui: &mut Ui<'_>,
        state: &mut SpringDragState,
        target: &mut [f32; 2],
        snap: Option<&dyn Fn([f32; 2]) -> [f32; 2]>,
        children: impl FnOnce(&mut Ui<'_>),
    ) {
        let now = ui.now();
        let reduced = ui.display_preferences().reduce_motion;
        if !state.initialized {
            let clamped = [
                target[0].clamp(self.limits[0][0], self.limits[0][1]),
                target[1].clamp(self.limits[1][0], self.limits[1][1]),
            ];
            state.shown = clamped;
            state.channels = [
                ValueChannel::new(clamped[0], now),
                ValueChannel::new(clamped[1], now),
            ];
            state.initialized = true;
        }

        let presentation = crate::Presentation::default()
            .translated(state.shown[0], state.shown[1])
            .scaled(self.scale);

        let (node_id, status, ()) = ui.container(
            SpringDragSpec {
                label: self.label,
                horizontal: self.horizontal,
                vertical: self.vertical,
                style: self.style,
                presentation,
            },
            children,
        );

        let clamp = |p: [f32; 2]| {
            [
                p[0].clamp(self.limits[0][0], self.limits[0][1]),
                p[1].clamp(self.limits[1][0], self.limits[1][1]),
            ]
        };

        if status.pressed {
            let origin = *state.press_origin.get_or_insert(state.shown);
            state.was_dragged = status.dragged;
            if status.dragged {
                let next_shown = [
                    apply_drag_bounds(self.bounds[0], origin[0] + status.delta[0], self.limits[0]),
                    apply_drag_bounds(self.bounds[1], origin[1] + status.delta[1], self.limits[1]),
                ];
                if next_shown != state.shown {
                    state.shown = next_shown;
                    *target = next_shown;
                    let next_pres = crate::Presentation::default()
                        .translated(state.shown[0], state.shown[1])
                        .scaled(self.scale);
                    if let Some(w) = ui
                        .tree
                        .pod_mut(node_id)
                        .widget
                        .as_deref_mut()
                        .and_then(|w| w.as_any_mut().downcast_mut::<SpringDragWidget>())
                    {
                        w.presentation = next_pres;
                    }
                    ui.tree.pod_mut(node_id).presentation = next_pres;
                    ui.tree.mark_dirty(
                        node_id,
                        DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS,
                    );
                }
            }
            state.channels = [
                ValueChannel::new(state.shown[0], now),
                ValueChannel::new(state.shown[1], now),
            ];
            return;
        }

        let mut velocity = [0., 0.];
        if let Some(release) = status.release {
            let origin = state.press_origin.take().unwrap_or(state.shown);
            let was_dragged = std::mem::replace(&mut state.was_dragged, false);
            if was_dragged {
                match release {
                    DragRelease::Up { velocity: v } => {
                        velocity = v;
                        let projected = clamp([
                            state.shown[0] + 0.499 * velocity[0],
                            state.shown[1] + 0.499 * velocity[1],
                        ]);
                        *target = if let Some(snap_fn) = snap {
                            snap_fn(projected)
                        } else {
                            clamp(state.shown)
                        };
                    }
                    DragRelease::Cancel => {
                        *target = if let Some(snap_fn) = snap {
                            snap_fn(clamp(origin))
                        } else {
                            clamp(origin)
                        };
                    }
                }
            }
        } else {
            state.press_origin = None;
            state.was_dragged = false;
        }

        *target = clamp(*target);
        let prev_shown = state.shown;
        let mut moving = false;
        for i in 0..2 {
            let mut anim = self.animation;
            if velocity[i] != 0. {
                anim.spring.velocity = velocity[i];
            }
            let (val, active) = state.channels[i].sample(now, target[i], anim, reduced);
            state.shown[i] = if matches!(self.bounds[i], DragBounds::Rigid) {
                val.clamp(self.limits[i][0], self.limits[i][1])
            } else {
                val
            };
            moving |= active;
        }
        if state.shown != prev_shown {
            let next_pres = crate::Presentation::default()
                .translated(state.shown[0], state.shown[1])
                .scaled(self.scale);
            if let Some(w) = ui
                .tree
                .pod_mut(node_id)
                .widget
                .as_deref_mut()
                .and_then(|w| w.as_any_mut().downcast_mut::<SpringDragWidget>())
            {
                w.presentation = next_pres;
            }
            ui.tree.pod_mut(node_id).presentation = next_pres;
            ui.tree.mark_dirty(
                node_id,
                DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS,
            );
        }
        if moving {
            ui.request_animation_frame();
        }
    }
}
