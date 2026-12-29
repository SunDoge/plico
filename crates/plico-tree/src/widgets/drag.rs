//! Pointer drag areas, drag-and-drop task boards, and spring-backed draggable handles.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use crate::native_drag_source::DragTransfer;
use crate::widget::prelude::*;
use plico::{
    Animation, CursorStyle, DragBounds, Modifiers, NativeDragOptions, NativeDragResponse,
    ValueChannel, transfer::Data,
};

fn drag_cursor(dragging: bool) -> CursorStyle {
    if dragging {
        CursorStyle::Grabbing
    } else {
        CursorStyle::Grab
    }
}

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

#[derive(Default)]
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
    crate::widget::impl_taffy_box_style!(Column);

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut style = self.style;
        if self.focusable() && cx.focus_visible() {
            style.border_width = style.border_width.max(1.);
            style.border_color = Some(Color::Focus);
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
        Some(drag_cursor(self.pointer.is_some()))
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            if let UiEvent::Key(key) = event
                && cx.focused()
                && key.is_plain_press()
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
                SemanticToggleState::On
            } else {
                SemanticToggleState::Off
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
}

/// An interactive container that reports pointer drag motion.
#[derive(Default)]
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

    impl_box_style_methods!(style);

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

    child_component!(DragAreaResponse);

    /// Mount the content and return the gesture response. The content result is discarded.
    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> DragAreaResponse {
        let (_, response, _) = ui.container(self, children);
        response
    }
}

pub fn drag_area(label: impl Into<String>) -> DragArea {
    DragArea {
        label: label.into(),
        ..Default::default()
    }
}

impl WidgetSpec for DragArea {
    type Widget = DragAreaWidget;
    type Response = DragAreaResponse;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            DragAreaWidget {
                label: self.label,
                activate_on_click: self.activate_on_click,
                switch_state: self.switch_state,
                style: self.style,
                native: self.native,
                ..Default::default()
            },
            DragAreaResponse::default(),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        dirty |= update_fields!(widget, self, ACCESS => label);
        dirty |= widget.style.update(self.style);
        widget.native = self.native;
        dirty |= update_fields!(widget, self, ACCESS => activate_on_click, switch_state);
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
// 2. Typed drag-and-drop (drag_drop_scope / drop_target_for / drag_source)
// ---------------------------------------------------------------------------

#[derive(plico::Defaults)]
struct DragDropState<T: Copy + 'static> {
    active: Option<(T, (f64, f64))>,
    dropped: Option<(T, (f64, f64))>,
}

type DragDropScope<T> = Rc<RefCell<DragDropState<T>>>;

/// Result reported by [`drop_target_for`] for a mounted node.
#[derive(Clone, Copy, Debug, plico::Defaults)]
pub struct DropTargetResponse<T> {
    pub over: Option<T>,
    pub dropped: Option<T>,
}

/// Provide a typed drag-and-drop coordination scope for descendant sources and targets.
pub fn drag_drop_scope<T: Copy + 'static, R>(
    ui: &mut Ui<'_>,
    body: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    ui.local(DragDropScope::<T>::default, |scope, ui| {
        let result = ui.provide(Rc::clone(scope), body);
        scope.borrow_mut().dropped = None;
        result
    })
}

/// Query whether a dragged `T` is hovering over or dropped onto `node_id`.
pub fn drop_target_for<T: Copy + 'static>(ui: &Ui<'_>, node_id: NodeId) -> DropTargetResponse<T> {
    let (Some(scope), Some(rect)) = (ui.env::<DragDropScope<T>>(), ui.rect_of(node_id)) else {
        return DropTargetResponse::default();
    };
    let state = scope.borrow();
    let hit = |(payload, point)| rect.contains(point).then_some(payload);
    DropTargetResponse {
        over: state.active.and_then(hit),
        dropped: state.dropped.and_then(hit),
    }
}

struct DragSourceWidget<T: Copy + 'static> {
    payload: T,
    scope: Option<DragDropScope<T>>,
    dragging: bool,
    style: BoxStyle,
}

impl<T: Copy + 'static> Widget for DragSourceWidget<T> {
    crate::widget::impl_taffy_box_style!(Row, paint);

    crate::widget::capabilities!(focusable = true, interactive = true);

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        Some(self.style.cursor.unwrap_or(CursorStyle::Pointer))
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let Some(scope) = &self.scope else {
            return EventResult::IGNORED;
        };
        match event {
            UiEvent::Pointer(ev) => {
                let payload = (self.payload, (ev.position.x, ev.position.y));
                match ev.phase {
                    PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                        cx.focus_self();
                        self.dragging = true;
                    }
                    PointerPhase::Move if self.dragging => {}
                    PointerPhase::Up if self.dragging => {
                        self.dragging = false;
                        let mut s = scope.borrow_mut();
                        if s.active.take().is_some() {
                            s.dropped = Some(payload);
                        }
                        return EventResult::REBUILD;
                    }
                    PointerPhase::Cancel if self.dragging => self.dragging = false,
                    _ => return EventResult::IGNORED,
                }
                scope.borrow_mut().active = self.dragging.then_some(payload);
            }
            UiEvent::Key(ev)
                if self.dragging && ev.phase == KeyPhase::Down && ev.key == "Escape" =>
            {
                self.dragging = false;
                scope.borrow_mut().active = None;
            }
            _ => return EventResult::IGNORED,
        }
        EventResult::REBUILD
    }
}

impl<T: Copy + 'static> WidgetSpec for super::Keyed<DragSourceWidget<T>> {
    mount_keyed!(DragSourceWidget<T>);

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, ()) {
        widget.payload = self.widget.payload;
        widget.scope = self.widget.scope;
        (widget.style.update(self.widget.style), ())
    }
}

/// Draggable row container emitting a typed `T` payload into the nearest [`drag_drop_scope`].
#[must_use = "call .show(ui, |ui| { ... }) to render"]
#[derive(plico::Defaults)]
#[required(payload)]
pub struct DragSource<T: Copy + 'static> {
    key: Option<Key>,
    payload: T,
    style: BoxStyle,
}

pub fn drag_source<T: Copy + 'static>(payload: T) -> DragSource<T> {
    DragSource::with_defaults(payload)
}

impl<T: Copy + 'static> DragSource<T> {
    impl_box_style_methods!(style);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        cursor(cursor: CursorStyle) => style.cursor = Some(cursor);
    }

    child_component!(C::Response);

    pub fn show<R>(self, ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let widget = DragSourceWidget {
            payload: self.payload,
            scope: ui.env::<DragDropScope<T>>().cloned(),
            dragging: false,
            style: self.style,
        };
        ui.container(
            super::Keyed {
                key: self.key,
                widget,
            },
            children,
        )
        .2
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

#[derive(Default)]
struct SpringDragWidget {
    label: String,
    horizontal_only: bool,
    pressed: bool,
    dragged: bool,
    start_pos: [f64; 2],
    current_delta: [f32; 2],
    samples: VecDeque<PointerSample>,
    pending_release: Option<DragRelease>,
    style: BoxStyle,
    presentation: crate::Presentation,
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
    crate::widget::impl_taffy_box_style!(Column, paint);

    fn presentation(&self) -> crate::Presentation {
        self.presentation
    }

    crate::widget::capabilities!(interactive = true);

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        Some(drag_cursor(self.dragged))
    }

    fn captured_cursor(&self) -> Option<CursorStyle> {
        Some(drag_cursor(self.dragged))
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
                let dx = pos[0] - self.start_pos[0];
                let dy = if self.horizontal_only {
                    0.
                } else {
                    pos[1] - self.start_pos[1]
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
        node.set_role_and_label(SemanticRole::Group, &self.label);
    }
}

#[derive(Default)]
struct SpringDragStatus {
    pressed: bool,
    dragged: bool,
    delta: [f32; 2],
    release: Option<DragRelease>,
}

impl WidgetSpec for SpringDragWidget {
    type Widget = Self;
    type Response = SpringDragStatus;

    fn mount(self) -> (Self, SpringDragStatus) {
        (self, SpringDragStatus::default())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, SpringDragStatus) {
        widget.horizontal_only = self.horizontal_only;
        let mut dirty = DirtyFlags::empty();
        dirty |= update_fields!(widget, self, ACCESS => label);
        dirty |= widget.style.update(self.style);
        dirty |= update_fields!(widget, self, ALL => presentation);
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
#[derive(plico::Defaults)]
pub struct SpringDragState {
    #[initial([ValueChannel::new(0.); 2])]
    channels: [ValueChannel; 2],
    shown: [f32; 2],
    press_origin: Option<[f32; 2]>,
    was_dragged: bool,
    initialized: bool,
}

impl SpringDragState {
    plico::field_getters! {
        (&self);
        shown: [f32; 2],
        dragging: bool => self.was_dragged,
    }
}

/// Owned spring-draggable container supporting elastic bounds, velocity projection,
/// snap points, and cancellation recovery.
#[must_use = "call .show(...) to render"]
pub struct DraggableBox {
    label: String,
    horizontal_only: bool,
    animation: Animation,
    limits: [[f32; 2]; 2],
    bounds: [DragBounds; 2],
    scale: f32,
    style: BoxStyle,
}

pub fn draggable_box(label: impl Into<String>) -> DraggableBox {
    DraggableBox {
        label: label.into(),
        horizontal_only: false,
        animation: Animation::SMOOTH,
        limits: [[0., 0.], [0., 0.]],
        bounds: [DragBounds::Rigid, DragBounds::Rigid],
        scale: 1.,
        style: BoxStyle::default(),
    }
}

impl DraggableBox {
    impl_box_style_methods!(style);

    plico::builder_setters! {
        horizontal_only() => horizontal_only = true;
        animation(animation: Animation);
        limits(x: [f32; 2], y: [f32; 2]) => limits = [x, y];
        bounds(x: DragBounds, y: DragBounds) => bounds = [x, y];
        scale(scale: f32);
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
        let reduced = ui.reduced_motion();
        let clamp = |p: [f32; 2]| {
            [
                p[0].clamp(self.limits[0][0], self.limits[0][1]),
                p[1].clamp(self.limits[1][0], self.limits[1][1]),
            ]
        };
        let presentation = |[x, y]: [f32; 2]| {
            crate::Presentation::default()
                .translated(x, y)
                .scaled(self.scale)
        };
        if !state.initialized {
            state.shown = clamp(*target);
            state.channels = state.shown.map(ValueChannel::new);
            state.initialized = true;
        }

        let (node_id, status, ()) = ui.container(
            SpringDragWidget {
                label: self.label,
                horizontal_only: self.horizontal_only,
                style: self.style,
                presentation: presentation(state.shown),
                ..Default::default()
            },
            children,
        );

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
                    update_spring_drag_presentation(ui, node_id, presentation(state.shown));
                }
            }
            state.channels = state.shown.map(ValueChannel::new);
            return;
        }

        let mut velocity = [0., 0.];
        if let Some(release) = status.release {
            let origin = state.press_origin.take().unwrap_or(state.shown);
            let was_dragged = std::mem::replace(&mut state.was_dragged, false);
            if was_dragged {
                let released = match release {
                    DragRelease::Up { velocity: v } => {
                        velocity = v;
                        if self.horizontal_only {
                            velocity[1] = 0.;
                        }
                        snap.map_or(state.shown, |snap| {
                            let projected =
                                std::array::from_fn(|i| state.shown[i] + 0.499 * velocity[i]);
                            snap(clamp(projected))
                        })
                    }
                    DragRelease::Cancel => snap.map_or(origin, |snap| snap(clamp(origin))),
                };
                // Keep the perpendicular coordinate even when a 2D snap callback changes it.
                *target = if self.horizontal_only {
                    [released[0], state.shown[1]]
                } else {
                    released
                };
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
            update_spring_drag_presentation(ui, node_id, presentation(state.shown));
        }
        ui.request_animation_frame_if(moving);
    }
}

fn update_spring_drag_presentation(
    ui: &mut Ui<'_>,
    node_id: NodeId,
    presentation: crate::Presentation,
) {
    let pod = ui.tree.pod_mut(node_id);
    if let Some(widget) = pod.widget_mut::<SpringDragWidget>() {
        widget.presentation = presentation;
    }
    pod.presentation = presentation;
    ui.tree.mark_dirty(node_id, DirtyFlags::ALL);
}
