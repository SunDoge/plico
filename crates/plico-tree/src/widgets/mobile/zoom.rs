//! Pinch-to-zoom, pan, and double-tap container for `plico-tree`
//! following MyGO `ui/mobile/zoom.go` (MIT).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use kurbo::{Affine, Rect as KurboRect};
use plico::{Animated, SpringOptions};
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

fn distance([x0, y0]: [f32; 2], [x1, y1]: [f32; 2]) -> f32 {
    (x1 - x0).hypot(y1 - y0)
}

fn scale_limits(options: ZoomOptions) -> [f32; 2] {
    let min = if options.min > 0. { options.min } else { 1. };
    let max = if options.max > min { options.max } else { 4. };
    [min, max]
}

struct ZoomInternal {
    state: ZoomState,
    pending: Option<ZoomState>,
    motion: Option<[Animated; 3]>,
    last_pointer: Option<[f32; 2]>,
    touches: Vec<(PointerId, [f32; 2])>,
    pinch_distance: Option<f32>,
    last_tap: Option<(Duration, [f32; 2])>,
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
            last_tap: None,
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

    fn finish_tap(
        &mut self,
        pointer: PointerId,
        position: [f32; 2],
        now: Duration,
        options: ZoomOptions,
    ) -> EventResult {
        if !self.down_pos.take().is_some_and(|(id, start)| {
            id == pointer && distance(start, position) <= DOUBLE_TAP_DISTANCE
        }) {
            return EventResult::HANDLED;
        }
        if self.last_tap.is_some_and(|(at, previous)| {
            now.saturating_sub(at) <= DOUBLE_TAP_WINDOW
                && distance(previous, position) <= DOUBLE_TAP_DISTANCE
        }) {
            self.last_tap = None;
            self.toggle_double_tap(position, options)
        } else {
            self.last_tap = Some((now, position));
            EventResult::HANDLED
        }
    }

    fn toggle_double_tap(&mut self, focal: [f32; 2], options: ZoomOptions) -> EventResult {
        let [min_s, max_s] = scale_limits(options);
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
        self.pending = Some(self.state);
        EventResult::REBUILD
    }
}

/// Interactive pinch, pan, wheel, and double-tap zoom container.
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
        let size = cx.layout_children(self.taffy_style(), constraints);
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

    fn accepts_multi_touch(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let rect = cx.rect();
        let [min_s, max_s] = scale_limits(self.options);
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
                                internal.pinch_distance = Some(
                                    distance(internal.touches[0].1, internal.touches[1].1).max(1.),
                                );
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
                                    let dist = distance(p0, p1).max(1.);
                                    let mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5];
                                    if let Some(prev_dist) = internal.pinch_distance {
                                        let ratio = dist / prev_dist;
                                        let next_scale = internal.state.scale * ratio;
                                        internal.zoom_around(next_scale, mid, min_s, max_s);
                                        internal.pending = Some(internal.state);
                                    }
                                    internal.pinch_distance = Some(dist);
                                    return EventResult::REBUILD;
                                }
                            }
                            return EventResult::HANDLED;
                        }
                        PointerPhase::Up | PointerPhase::Cancel => {
                            internal.touches.retain(|(id, _)| *id != ev.properties.id);
                            if internal.touches.len() < 2 {
                                internal.pinch_distance = None;
                            }
                            if ev.phase == PointerPhase::Up {
                                return internal.finish_tap(
                                    ev.properties.id,
                                    local,
                                    cx.now(),
                                    self.options,
                                );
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
                        internal.finish_tap(ev.properties.id, local, cx.now(), self.options)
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
                GestureEvent::Pinch {
                    delta,
                    phase,
                    position,
                } => {
                    if *phase == GesturePhase::Cancelled || internal.touches.len() >= 2 {
                        return EventResult::HANDLED;
                    }
                    let focal = position
                        .map(|p| [(p.x - rect.x0) as f32, (p.y - rect.y0) as f32])
                        .or(internal.last_pointer)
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
                    internal.toggle_double_tap(focal, self.options)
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
