//! Pinch-to-zoom, pan, and double-tap container for `plico-tree`
//! following MyGO `ui/mobile/zoom.go` (MIT).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use kurbo::{Affine, Rect as KurboRect};
use plico::SpringOptions;
use plico_motion::Animated;
use plico_renderer::{
    GestureEvent, GesturePhase, PointerButton, PointerPhase, PointerType, SemanticNode,
    SemanticRole, UiEvent, platform::event::PointerId,
};

pub use plico::widgets::mobile::{ZoomOptions, ZoomState};

use crate::style::FlexDirection;
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Scene, Size, Ui,
    Widget, WidgetSpec,
};

const DOUBLE_TAP_WINDOW: Duration = Duration::from_millis(400);
const DOUBLE_TAP_DISTANCE: f32 = 24.;

struct ZoomInternal {
    state: ZoomState,
    pending: Option<ZoomState>,
    motion: Option<[Animated; 3]>,
    last_pointer: Option<[f32; 2]>,
    touches: Vec<(PointerId, [f32; 2])>,
    pinch_distance: Option<f32>,
    pinch_midpoint: Option<[f32; 2]>,
    last_tap_time: Option<Duration>,
    last_tap_pos: Option<[f32; 2]>,
    down_pos: Option<(PointerId, [f32; 2])>,
    size: [f32; 2],
}

impl Default for ZoomInternal {
    fn default() -> Self {
        Self {
            state: ZoomState::default(),
            pending: None,
            motion: None,
            last_pointer: None,
            touches: Vec::new(),
            pinch_distance: None,
            pinch_midpoint: None,
            last_tap_time: None,
            last_tap_pos: None,
            down_pos: None,
            size: [280., 180.],
        }
    }
}

impl ZoomInternal {
    fn presentation(&mut self, now: Duration, reduced: bool) -> ([f32; 3], bool) {
        let target = [self.state.scale, self.state.x, self.state.y].map(f64::from);
        let motion = self.motion.get_or_insert_with(|| target.map(Animated::new));
        let mut active = false;
        let mut sample = [0.; 3];
        for ((axis, value), sample) in motion.iter_mut().zip(target).zip(&mut sample) {
            axis.set_reduced(reduced);
            if value != axis.target() {
                axis.retarget_spring(now, value, SpringOptions::SNAPPY.physics());
            }
            *sample = axis.value(now) as f32;
            active |= axis.active(now);
        }
        (sample, active)
    }

    fn clamp(&mut self, min_scale: f32, max_scale: f32) {
        self.state.scale = self.state.scale.clamp(min_scale, max_scale);
        let max_x = (self.size[0] * (self.state.scale - 1.) * 0.5).max(0.);
        let max_y = (self.size[1] * (self.state.scale - 1.) * 0.5).max(0.);
        self.state.x = self.state.x.clamp(-max_x, max_x);
        self.state.y = self.state.y.clamp(-max_y, max_y);
        if self.state.x.abs() < 1e-4 {
            self.state.x = 0.;
        }
        if self.state.y.abs() < 1e-4 {
            self.state.y = 0.;
        }
    }

    fn zoom_around(&mut self, new_scale: f32, focal: [f32; 2], min_scale: f32, max_scale: f32) {
        let old_scale = self.state.scale.max(0.01);
        let clamped = new_scale.clamp(min_scale, max_scale);
        let ratio = clamped / old_scale;
        let cx = self.size[0] * 0.5;
        let cy = self.size[1] * 0.5;
        let fx = focal[0] - cx;
        let fy = focal[1] - cy;
        self.state.x = fx - (fx - self.state.x) * ratio;
        self.state.y = fy - (fy - self.state.y) * ratio;
        self.state.scale = clamped;
        self.clamp(min_scale, max_scale);
    }

    fn toggle_double_tap(&mut self, focal: [f32; 2], options: ZoomOptions) {
        let min_s = if options.min > 0. { options.min } else { 1. };
        let max_s = if options.max > min_s { options.max } else { 4. };
        let double_s = if options.double_tap > min_s {
            options.double_tap
        } else {
            2.
        };
        if self.state.scale > min_s + 0.05 {
            self.state.reset();
        } else {
            self.zoom_around(double_s, focal, min_s, max_s);
        }
    }
}

/// Interactive pinch, pan, wheel, and double-tap zoom container.
#[track_caller]
#[rustfmt::skip]
pub fn zoomable(
    ui: &mut Ui<'_>,
    label: &str,
    view: &mut ZoomState,
    options: ZoomOptions,
    content: impl FnOnce(&mut Ui<'_>),
) {
    ui.local(
        || Rc::new(RefCell::new(ZoomInternal::default())),
        |internal_rc, ui| {
            let ([scale, x, y], active) = {
                let mut internal = internal_rc.borrow_mut();
                if let Some(next) = internal.pending.take() {
                    *view = next;
                } else {
                    internal.state = *view;
                }
                internal.presentation(ui.now(), ui.display_preferences().reduce_motion)
            };
            if active {
                ui.request_animation_frame();
            }
            let (owner, ()) = ui.widget(ZoomSpec {
                label: label.to_owned(),
                options,
                internal: Rc::clone(internal_rc),
            });
            ui.with_parent(owner, |ui| {
                crate::widgets::column().width_full().height_full().translate(x, y).scale(scale.max(f32::EPSILON))
                    .show(ui, content);
            });
        },
    );
}

struct ZoomSpec {
    label: String,
    options: ZoomOptions,
    internal: Rc<RefCell<ZoomInternal>>,
}

struct ZoomWidget {
    label: String,
    options: ZoomOptions,
    internal: Rc<RefCell<ZoomInternal>>,
    taffy_layout: super::super::flex::TaffyLayout,
}

impl WidgetSpec for ZoomSpec {
    type Widget = ZoomWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            ZoomWidget {
                label: self.label,
                options: self.options,
                internal: self.internal,
                taffy_layout: super::super::flex::TaffyLayout::default(),
            },
            (),
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::PAINT;
        if w.label != self.label {
            w.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        w.options = self.options;
        w.internal = self.internal;
        (dirty, ())
    }
}

impl Widget for ZoomWidget {
    fn taffy_style(&self) -> taffy::Style {
        let style = crate::BoxStyle {
            width: crate::Length::Percent(100.),
            height: crate::Length::Percent(100.),
            clip: true,
            ..crate::BoxStyle::default()
        };
        style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = self.taffy_layout.run(self.taffy_style(), cx, constraints);
        self.internal.borrow_mut().size = [size.width, size.height];
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        scene.push_clip_layer(
            Affine::IDENTITY,
            &KurboRect::new(0., 0., rect.width(), rect.height()),
        );
        cx.paint_children(scene);
        scene.pop_layer();
    }

    fn interactive(&self) -> bool {
        true
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let rect = cx.rect();
        let min_s = if self.options.min > 0. {
            self.options.min
        } else {
            1.
        };
        let max_s = if self.options.max > min_s {
            self.options.max
        } else {
            4.
        };
        let mut internal = self.internal.borrow_mut();
        internal.size = [rect.width() as f32, rect.height() as f32];

        match event {
            UiEvent::Pointer(ev) => {
                let local = [
                    (ev.position.x - rect.x0) as f32,
                    (ev.position.y - rect.y0) as f32,
                ];
                let is_touch = ev.properties.pointer_type == PointerType::Touch;
                internal.last_pointer = Some(local);

                if is_touch {
                    match ev.phase {
                        PointerPhase::Down => {
                            if let Some((_, p)) = internal
                                .touches
                                .iter_mut()
                                .find(|(id, _)| *id == ev.properties.id)
                            {
                                *p = local;
                            } else {
                                internal.touches.push((ev.properties.id, local));
                            }
                            if internal.touches.len() == 1 {
                                internal.down_pos = Some((ev.properties.id, local));
                            } else if internal.touches.len() == 2 {
                                internal.down_pos = None;
                                let p0 = internal.touches[0].1;
                                let p1 = internal.touches[1].1;
                                let dist = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
                                let mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5];
                                internal.pinch_distance = Some(dist.max(1.));
                                internal.pinch_midpoint = Some(mid);
                            }
                            return EventResult::HANDLED;
                        }
                        PointerPhase::Move => {
                            if let Some((_, p)) = internal
                                .touches
                                .iter_mut()
                                .find(|(id, _)| *id == ev.properties.id)
                            {
                                *p = local;
                                if internal.touches.len() >= 2 {
                                    let p0 = internal.touches[0].1;
                                    let p1 = internal.touches[1].1;
                                    let dist = (p1[0] - p0[0]).hypot(p1[1] - p0[1]).max(1.);
                                    let mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5];
                                    if let Some(prev_dist) = internal.pinch_distance {
                                        let ratio = dist / prev_dist;
                                        let next_scale = internal.state.scale * ratio;
                                        internal.zoom_around(next_scale, mid, min_s, max_s);
                                        internal.pending = Some(internal.state);
                                    }
                                    internal.pinch_distance = Some(dist);
                                    internal.pinch_midpoint = Some(mid);
                                    return EventResult::REBUILD;
                                }
                            }
                            return EventResult::HANDLED;
                        }
                        PointerPhase::Up | PointerPhase::Cancel => {
                            internal.touches.retain(|(id, _)| *id != ev.properties.id);
                            if internal.touches.len() < 2 {
                                internal.pinch_distance = None;
                                internal.pinch_midpoint = None;
                            }
                            if ev.phase == PointerPhase::Up
                                && let Some((id, start)) = internal.down_pos.take()
                                && id == ev.properties.id
                                && (local[0] - start[0]).hypot(local[1] - start[1])
                                    <= DOUBLE_TAP_DISTANCE
                            {
                                let now = cx.now();
                                if let (Some(prev_t), Some(prev_p)) =
                                    (internal.last_tap_time, internal.last_tap_pos)
                                    && now.saturating_sub(prev_t) <= DOUBLE_TAP_WINDOW
                                    && (local[0] - prev_p[0]).hypot(local[1] - prev_p[1])
                                        <= DOUBLE_TAP_DISTANCE
                                {
                                    internal.last_tap_time = None;
                                    internal.last_tap_pos = None;
                                    internal.toggle_double_tap(local, self.options);
                                    internal.pending = Some(internal.state);
                                    return EventResult::REBUILD;
                                }
                                internal.last_tap_time = Some(now);
                                internal.last_tap_pos = Some(local);
                            }
                            return EventResult::HANDLED;
                        }
                        _ => return EventResult::IGNORED,
                    }
                }

                // Mouse double-click
                match ev.phase {
                    PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                        internal.down_pos = Some((ev.properties.id, local));
                        EventResult::HANDLED
                    }
                    PointerPhase::Up if ev.button == Some(PointerButton::Primary) => {
                        if let Some((id, start)) = internal.down_pos.take()
                            && id == ev.properties.id
                            && (local[0] - start[0]).hypot(local[1] - start[1])
                                <= DOUBLE_TAP_DISTANCE
                        {
                            let now = cx.now();
                            if let (Some(prev_t), Some(prev_p)) =
                                (internal.last_tap_time, internal.last_tap_pos)
                                && now.saturating_sub(prev_t) <= DOUBLE_TAP_WINDOW
                                && (local[0] - prev_p[0]).hypot(local[1] - prev_p[1])
                                    <= DOUBLE_TAP_DISTANCE
                            {
                                internal.last_tap_time = None;
                                internal.last_tap_pos = None;
                                internal.toggle_double_tap(local, self.options);
                                internal.pending = Some(internal.state);
                                return EventResult::REBUILD;
                            }
                            internal.last_tap_time = Some(now);
                            internal.last_tap_pos = Some(local);
                        }
                        EventResult::HANDLED
                    }
                    PointerPhase::Move => EventResult::HANDLED,
                    _ => EventResult::IGNORED,
                }
            }
            UiEvent::Wheel(ev) => {
                internal.state.x -= ev.delta_x as f32;
                internal.state.y -= ev.delta_y as f32;
                internal.clamp(min_s, max_s);
                internal.pending = Some(internal.state);
                EventResult::REBUILD
            }
            UiEvent::Gesture(ev) => match ev {
                GestureEvent::Pinch { delta, phase, .. } => {
                    if *phase == GesturePhase::Cancelled || internal.touches.len() >= 2 {
                        return EventResult::HANDLED;
                    }
                    let focal = internal
                        .last_pointer
                        .unwrap_or([internal.size[0] * 0.5, internal.size[1] * 0.5]);
                    let next_scale = internal.state.scale * (1. + *delta as f32);
                    internal.zoom_around(next_scale, focal, min_s, max_s);
                    internal.pending = Some(internal.state);
                    EventResult::REBUILD
                }
                GestureEvent::Pan {
                    delta_x,
                    delta_y,
                    phase,
                    ..
                } => {
                    if *phase == GesturePhase::Cancelled {
                        return EventResult::HANDLED;
                    }
                    internal.state.x += *delta_x as f32;
                    internal.state.y += *delta_y as f32;
                    internal.clamp(min_s, max_s);
                    internal.pending = Some(internal.state);
                    EventResult::REBUILD
                }
                GestureEvent::DoubleTap => {
                    let focal = internal
                        .last_pointer
                        .unwrap_or([internal.size[0] * 0.5, internal.size[1] * 0.5]);
                    internal.toggle_double_tap(focal, self.options);
                    internal.pending = Some(internal.state);
                    EventResult::REBUILD
                }
                _ => EventResult::IGNORED,
            },
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Image;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}
