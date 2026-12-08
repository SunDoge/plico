//! Revealable row actions for `plico-tree` following MyGO `ui/mobile/swipe.go` (MIT).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use plico::{Align, Color, Direction, Justify, Position};
use plico_renderer::{
    PointerButton, PointerPhase, PointerType, UiEvent, platform::event::PointerId,
};

pub use plico::widgets::mobile::{SwipeAction, SwipeOptions, SwipeSelection};

use crate::style::FlexDirection;
use crate::widgets::{button_base, column, row, text};
use crate::{
    BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Presentation, Scene, Size,
    Ui, Widget, WidgetSpec,
};

const ACTION_WIDTH: f32 = 80.;
const DRAG_THRESHOLD: f32 = 6.;
const STALE_VELOCITY: Duration = Duration::from_millis(50);

/// Controlled swipe state that can be retained across unmounts and closed programmatically.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct SwipeState {
    offset: f32,
    open: bool,
}

impl SwipeState {
    pub fn close(&mut self) {
        *self = Self::default();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }
}

#[derive(Default)]
struct SwipePhysics {
    position: f32,
    velocity: f32,
    target: f32,
    pending_target: Option<f32>,
    last_time: Option<Duration>,
    dragging: bool,
    pointer: Option<PointerId>,
    start_x: f32,
    start_y: f32,
    start_pos: f32,
    last_x: f32,
    last_move_time: Option<Duration>,
    locked_horizontal: bool,
    width: f32,
}

impl SwipePhysics {
    fn at_rest(&self) -> bool {
        !self.dragging && (self.position - self.target).abs() < 0.25 && self.velocity.abs() < 1.0
    }

    fn step(&mut self, now: Duration) -> bool {
        if self.dragging {
            self.last_time = Some(now);
            return false;
        }
        let dt = self
            .last_time
            .replace(now)
            .map_or(0., |prev| now.saturating_sub(prev).as_secs_f32().min(0.05));
        if self.at_rest() {
            self.position = self.target;
            self.velocity = 0.;
            self.last_time = None;
            return false;
        }
        if dt > 0. {
            let k = 380.0_f32;
            let c = 38.0_f32;
            let mut rem = dt;
            let sub = 1. / 240.;
            while rem > 0. {
                let h = rem.min(sub);
                let acc = -k * (self.position - self.target) - c * self.velocity;
                self.velocity += acc * h;
                self.position += self.velocity * h;
                rem -= h;
            }
            if (self.position - self.target).abs() < 0.25 && self.velocity.abs() < 1.0 {
                self.position = self.target;
                self.velocity = 0.;
                self.last_time = None;
                return false;
            }
        }
        true
    }
}

fn elastic(value: f32, min: f32, max: f32, span: f32) -> f32 {
    let span = span.max(120.);
    if value < min {
        let over = min - value;
        min - (over * span * 0.55) / (over + span * 0.55)
    } else if value > max {
        let over = value - max;
        max + (over * span * 0.55) / (over + span * 0.55)
    } else {
        value
    }
}

/// Slide the content to reveal its leading or trailing actions. Activating an action
/// returns its side and index and closes the row.
#[crate::component]
#[rustfmt::skip]
pub fn swipe_row(
    ui: &mut Ui<'_>,
    state: Option<&mut SwipeState>,
    options: SwipeOptions<'_>,
    content: impl FnOnce(&mut Ui<'_>),
) -> Option<SwipeSelection> {
    let now = ui.now();
    let dir = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
    let sign = if dir == Direction::Rtl { -1. } else { 1. };
    let leading_offset = sign * options.leading.len() as f32 * ACTION_WIDTH;
    let trailing_offset = -sign * options.trailing.len() as f32 * ACTION_WIDTH;
    let min_x = leading_offset.min(trailing_offset);
    let max_x = leading_offset.max(trailing_offset);

    ui.local(
        || {
            (
                SwipeState::default(),
                Rc::new(RefCell::new(SwipePhysics::default())),
            )
        },
        |(local_state, phys_rc), ui| {
            let state = state.unwrap_or(local_state);
            {
                let mut phys = phys_rc.borrow_mut();
                if let Some(next_target) = phys.pending_target.take() {
                    phys.target = next_target;
                    state.offset = next_target * sign;
                } else {
                    let desired_target = sign * state.offset;
                    if !phys.dragging && (phys.target - desired_target).abs() > 0.5 {
                        phys.target = desired_target;
                        phys.last_time = Some(now);
                    }
                }
                if phys.step(now) {
                    ui.request_animation_frame();
                }
                if phys.at_rest() {
                    state.open = state.offset.abs() > 0.5;
                }
            }
            let shown = phys_rc.borrow().position;
            let exposed = shown * sign;
            let mut activated = None;

            column().width_percent(100.).clip(true).position(Position::Relative).show(ui, |ui| {
                // Action buttons behind the face, only mounted when revealed.
                if !options.leading.is_empty() && exposed > 0.5 {
                    let is_right = dir == Direction::Rtl;
                    row().absolute(0., 0.).width_percent(100.).height_percent(100.).align(Align::Stretch)
                        .justify(if is_right { Justify::End } else { Justify::Start }).show(ui, |ui| {
                            for (i, action) in options.leading.iter().enumerate() {
                                if exposed <= ACTION_WIDTH * i as f32 {
                                    continue;
                                }
                                let bg = action.color.unwrap_or(if action.destructive {
                                    Color::Danger
                                } else {
                                    Color::Accent
                                });
                                if button_base(action.label).key(("leading", i)).width(ACTION_WIDTH).shrink(0.)
                                    .align(Align::Center).justify(Justify::Center).background(bg)
                                    .show_children(ui, |ui| {
                                        text(action.label).font_size(14.).color(Color::Literal(0xffffff)).show(ui);
                                    }).response.clicked()
                                {
                                    activated = Some(SwipeSelection::Leading(i));
                                }
                            }
                        });
                }
                if !options.trailing.is_empty() && exposed < -0.5 {
                    let is_left = dir == Direction::Rtl;
                    row().absolute(0., 0.).width_percent(100.).height_percent(100.).align(Align::Stretch)
                        .justify(if is_left { Justify::Start } else { Justify::End }).show(ui, |ui| {
                            let count = options.trailing.len();
                            for (i, action) in options.trailing.iter().enumerate() {
                                let from_edge = count - 1 - i;
                                if (-exposed) <= ACTION_WIDTH * from_edge as f32 {
                                    continue;
                                }
                                let bg = action.color.unwrap_or(if action.destructive {
                                    Color::Danger
                                } else {
                                    Color::Accent
                                });
                                if button_base(action.label).key(("trailing", i)).width(ACTION_WIDTH).shrink(0.)
                                    .align(Align::Center).justify(Justify::Center).background(bg)
                                    .show_children(ui, |ui| {
                                        text(action.label).font_size(14.).color(Color::Literal(0xffffff)).show(ui);
                                    }).response.clicked()
                                {
                                    activated = Some(SwipeSelection::Trailing(i));
                                }
                            }
                        });
                }

                // Sliding face.
                let (face_id, ()) = ui.widget(SwipeFaceSpec {
                    physics: Rc::clone(phys_rc),
                    offset_x: shown,
                    min_x,
                    max_x,
                    snaps: [0., trailing_offset, leading_offset],
                });
                let pres = Presentation::default().translated(shown, 0.);
                if ui.tree.pod(face_id).presentation != pres {
                    ui.tree.pod_mut(face_id).presentation = pres;
                    ui.tree.mark_dirty(face_id, DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS);
                }
                ui.with_parent(face_id, content);
            });

            if activated.is_some() {
                state.close();
                let mut phys = phys_rc.borrow_mut();
                phys.target = 0.;
                phys.last_time = Some(now);
                ui.request_animation_frame();
            }
            activated
        },
    )
}

struct SwipeFaceSpec {
    physics: Rc<RefCell<SwipePhysics>>,
    offset_x: f32,
    min_x: f32,
    max_x: f32,
    snaps: [f32; 3],
}

struct SwipeFaceWidget {
    physics: Rc<RefCell<SwipePhysics>>,
    offset_x: f32,
    min_x: f32,
    max_x: f32,
    snaps: [f32; 3],
    taffy_layout: super::super::flex::TaffyLayout,
}

impl SwipeFaceWidget {
    fn box_style(&self) -> crate::BoxStyle {
        crate::BoxStyle {
            width: crate::Length::Percent(100.),
            background: Some(Color::Surface),
            ..crate::BoxStyle::default()
        }
    }
}

impl WidgetSpec for SwipeFaceSpec {
    type Widget = SwipeFaceWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SwipeFaceWidget {
                physics: self.physics,
                offset_x: self.offset_x,
                min_x: self.min_x,
                max_x: self.max_x,
                snaps: self.snaps,
                taffy_layout: super::super::flex::TaffyLayout::default(),
            },
            (),
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let moved = (w.offset_x - self.offset_x).abs() > 1e-3;
        w.physics = self.physics;
        w.offset_x = self.offset_x;
        w.min_x = self.min_x;
        w.max_x = self.max_x;
        w.snaps = self.snaps;
        let dirty = if moved {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS
        } else {
            DirtyFlags::empty()
        };
        (dirty, ())
    }
}

impl Widget for SwipeFaceWidget {
    fn presentation(&self) -> Presentation {
        Presentation::default().translated(self.offset_x, 0.)
    }

    fn taffy_style(&self) -> taffy::Style {
        self.box_style().to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = self.taffy_layout.run(self.taffy_style(), cx, constraints);
        self.physics.borrow_mut().width = size.width;
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.box_style());
        cx.paint_children(scene);
    }

    fn interactive(&self) -> bool {
        true
    }

    fn observe_pointer_down(&mut self, cx: &mut EventCx<'_>, ev: &plico_renderer::PointerEvent) {
        let is_touch = ev.properties.pointer_type == PointerType::Touch;
        if ev.button != Some(PointerButton::Primary) && !is_touch {
            return;
        }
        let mut phys = self.physics.borrow_mut();
        if phys.pointer.is_some() {
            return;
        }
        phys.pointer = Some(ev.properties.id);
        phys.start_x = ev.position.x as f32;
        phys.start_y = ev.position.y as f32;
        phys.last_x = phys.start_x;
        phys.start_pos = phys.position;
        phys.last_move_time = Some(cx.now());
        phys.velocity = 0.;
        phys.locked_horizontal = false;
        phys.dragging = false;
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        let is_touch = ev.properties.pointer_type == PointerType::Touch;
        let now = cx.now();
        let mut phys = self.physics.borrow_mut();
        match ev.phase {
            PointerPhase::Down if ev.button == Some(PointerButton::Primary) || is_touch => {
                if phys.pointer.is_some() {
                    return EventResult::IGNORED;
                }
                phys.pointer = Some(ev.properties.id);
                phys.start_x = ev.position.x as f32;
                phys.start_y = ev.position.y as f32;
                phys.last_x = phys.start_x;
                phys.start_pos = phys.position;
                phys.last_move_time = Some(now);
                phys.velocity = 0.;
                phys.locked_horizontal = false;
                phys.dragging = false;
                EventResult::HANDLED
            }
            PointerPhase::Move if phys.pointer == Some(ev.properties.id) => {
                let x = ev.position.x as f32;
                let y = ev.position.y as f32;
                let dx = x - phys.start_x;
                let dy = y - phys.start_y;
                if !phys.locked_horizontal {
                    if dy.abs() > DRAG_THRESHOLD && dy.abs() > dx.abs() {
                        // Yield to vertical scroll!
                        phys.pointer = None;
                        phys.dragging = false;
                        return EventResult::IGNORED;
                    }
                    if dx.abs() < DRAG_THRESHOLD && !is_touch {
                        return EventResult::HANDLED;
                    }
                    if dx.abs() >= DRAG_THRESHOLD
                        || (is_touch && dx.abs() > dy.abs() && dx.abs() > 2.)
                    {
                        phys.locked_horizontal = true;
                        phys.dragging = true;
                    } else {
                        return EventResult::HANDLED;
                    }
                }
                if let Some(prev_t) = phys.last_move_time {
                    let dt = now.saturating_sub(prev_t).as_secs_f32();
                    if dt > 1e-4 {
                        phys.velocity = (x - phys.last_x) / dt;
                    }
                }
                phys.last_x = x;
                phys.last_move_time = Some(now);
                phys.position = elastic(phys.start_pos + dx, self.min_x, self.max_x, phys.width);
                EventResult::REBUILD
            }
            PointerPhase::Up if phys.pointer == Some(ev.properties.id) => {
                let was_dragging = phys.dragging;
                phys.pointer = None;
                phys.dragging = false;
                phys.locked_horizontal = false;
                if !was_dragging {
                    return EventResult::IGNORED;
                }
                let stale = phys
                    .last_move_time
                    .is_none_or(|t| now.saturating_sub(t) > STALE_VELOCITY);
                let v = if stale { 0. } else { phys.velocity };
                let projected = (phys.position + v * 0.499).clamp(self.min_x, self.max_x);
                let mut best = self.snaps[0];
                let mut best_dist = (projected - best).abs();
                for &s in &self.snaps[1..] {
                    let d = (projected - s).abs();
                    if d < best_dist {
                        best = s;
                        best_dist = d;
                    }
                }
                phys.target = best;
                phys.pending_target = Some(best);
                phys.velocity = v;
                phys.last_time = Some(now);
                EventResult::REBUILD
            }
            PointerPhase::Cancel if phys.pointer == Some(ev.properties.id) => {
                phys.pointer = None;
                phys.dragging = false;
                phys.locked_horizontal = false;
                phys.target = phys.start_pos;
                phys.pending_target = Some(phys.start_pos);
                phys.velocity = 0.;
                phys.last_time = Some(now);
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    crate::impl_widget_any!();
}
