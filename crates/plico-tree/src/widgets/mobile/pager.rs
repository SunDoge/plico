//! Horizontal swipe pager & page indicator dots for `plico-tree`
//! following MyGO `ui/mobile/pager.go` (MIT).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use plico::{Align, Color, Justify, Position};
use plico_renderer::{
    PointerButton, PointerPhase, PointerType, SemanticNode, SemanticRole, UiEvent,
    platform::event::PointerId,
};

use crate::style::FlexDirection;
use crate::widgets::{column, row};
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Presentation,
    Scene, Size, Ui, Widget, WidgetSpec,
};

const DRAG_THRESHOLD: f32 = 6.;
const STALE_VELOCITY: Duration = Duration::from_millis(50);

struct PagerPhysics {
    /// Current horizontal offset in pixels (negative for later pages: `-index * width`).
    offset: f32,
    velocity: f32,
    target_page: usize,
    pending_page: Option<usize>,
    last_width: f32,
    last_time: Option<Duration>,
    dragging: bool,
    pointer: Option<PointerId>,
    start_x: f32,
    start_y: f32,
    start_offset: f32,
    last_x: f32,
    last_move_time: Option<Duration>,
    locked_horizontal: bool,
}

impl Default for PagerPhysics {
    fn default() -> Self {
        Self {
            offset: 0.,
            velocity: 0.,
            target_page: 0,
            pending_page: None,
            last_width: 0.,
            last_time: None,
            dragging: false,
            pointer: None,
            start_x: 0.,
            start_y: 0.,
            start_offset: 0.,
            last_x: 0.,
            last_move_time: None,
            locked_horizontal: false,
        }
    }
}

impl PagerPhysics {
    fn target_offset(&self) -> f32 {
        -(self.target_page as f32) * self.last_width
    }

    fn at_rest(&self) -> bool {
        !self.dragging
            && (self.offset - self.target_offset()).abs() < 0.25
            && self.velocity.abs() < 1.0
    }

    fn step(&mut self, now: Duration, reduce_motion: bool) -> bool {
        if self.dragging {
            self.last_time = Some(now);
            return false;
        }
        let target = self.target_offset();
        if reduce_motion {
            self.offset = target;
            self.velocity = 0.;
            self.last_time = None;
            return false;
        }
        let dt = self
            .last_time
            .replace(now)
            .map_or(0., |prev| now.saturating_sub(prev).as_secs_f32().min(0.05));
        if self.at_rest() {
            self.offset = target;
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
                let acc = -k * (self.offset - target) - c * self.velocity;
                self.velocity += acc * h;
                self.offset += self.velocity * h;
                rem -= h;
            }
            if (self.offset - target).abs() < 0.25 && self.velocity.abs() < 1.0 {
                self.offset = target;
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

/// Swipeable horizontal page container. Only mounts pages near the active index.
#[track_caller]
#[rustfmt::skip]
pub fn page_view(
    ui: &mut Ui<'_>,
    label: &str,
    selected: &mut usize,
    count: usize,
    mut render: impl FnMut(&mut Ui<'_>, usize),
) {
    if count == 0 {
        return;
    }
    if *selected >= count {
        *selected = count - 1;
    }
    let now = ui.now();
    let reduce_motion = ui.display_preferences().reduce_motion;

    ui.local(
        || Rc::new(RefCell::new(PagerPhysics::default())),
        |phys_rc, ui| {
            let (offset, width) = {
                let mut phys = phys_rc.borrow_mut();
                if let Some(next_page) = phys.pending_page.take() {
                    let clamped = next_page.min(count - 1);
                    *selected = clamped;
                    phys.target_page = clamped;
                } else if !phys.dragging && phys.target_page != *selected {
                    phys.target_page = *selected;
                    phys.last_time = Some(now);
                }
                if phys.step(now, reduce_motion) {
                    ui.request_animation_frame();
                }
                (phys.offset, phys.last_width)
            };

            let active = *selected;
            let start = active.saturating_sub(1);
            let end = (active + 1).min(count - 1);

            let (pager_id, ()) = ui.widget(PagerSpec {
                label: label.to_owned(),
                count,
                physics: Rc::clone(phys_rc),
            });
            ui.with_parent(pager_id, |ui| {
                let page_w = if width > 0. { width } else { ui.viewport_size()[0].max(1.) };
                for i in start..=end {
                    let page_left = i as f32 * page_w + offset;
                    ui.keyed(i, |ui| {
                        let (slot_id, ()) = ui.widget(PagerPageSpec { width: page_w });
                        let pres = Presentation::default().translated(page_left, 0.);
                        if ui.tree.pod(slot_id).presentation != pres {
                            ui.tree.pod_mut(slot_id).presentation = pres;
                            ui.tree.mark_dirty(slot_id, DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS);
                        }
                        ui.with_parent(slot_id, |ui| render(ui, i));
                    });
                }
            });
        },
    );
}

/// Page indicator dots for `page_view`.
#[track_caller]
#[rustfmt::skip]
pub fn page_dots(ui: &mut Ui<'_>, selected: usize, count: usize) {
    row().gap(6.).align(Align::Center).justify(Justify::Center).width_percent(100.).show(ui, |ui| {
        for i in 0..count {
            let active = i == selected;
            column().key(i).width(if active { 8. } else { 6. }).height(if active { 8. } else { 6. }).radius(4.)
                .background(if active { Color::Accent } else { Color::Border }).show(ui, |_| {});
        }
    });
}

struct PagerSpec {
    label: String,
    count: usize,
    physics: Rc<RefCell<PagerPhysics>>,
}

struct PagerWidget {
    label: String,
    count: usize,
    physics: Rc<RefCell<PagerPhysics>>,
}

impl WidgetSpec for PagerSpec {
    type Widget = PagerWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            PagerWidget {
                label: self.label,
                count: self.count,
                physics: self.physics,
            },
            (),
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if w.label != self.label {
            w.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        w.count = self.count;
        w.physics = self.physics;
        (dirty, ())
    }
}

impl Widget for PagerWidget {
    fn taffy_style(&self) -> taffy::Style {
        let style = crate::BoxStyle {
            width: crate::Length::Percent(100.),
            height: crate::Length::Percent(100.),
            clip: true,
            position: Position::Relative,
            ..crate::BoxStyle::default()
        };
        style.to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = Size::new(
            constraints.max.width.min(100_000.),
            constraints.max.height.min(100_000.),
        );
        {
            let mut phys = self.physics.borrow_mut();
            if (phys.last_width - size.width).abs() > 0.5 && size.width > 0. {
                phys.last_width = size.width;
                if !phys.dragging {
                    phys.offset = -(phys.target_page as f32) * size.width;
                }
            }
        }
        let child_constraints = BoxConstraints::tight(size);
        for child in cx.children() {
            cx.layout_child(child, child_constraints);
            cx.tree.set_child_origin(child, crate::Point::ZERO);
        }
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        scene.push_clip_layer(
            kurbo::Affine::IDENTITY,
            &kurbo::Rect::new(0., 0., rect.width(), rect.height()),
        );
        cx.paint_children(scene);
        scene.pop_layer();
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
        if phys.dragging {
            return;
        }
        phys.pointer = Some(ev.properties.id);
        phys.start_x = ev.position.x as f32;
        phys.start_y = ev.position.y as f32;
        phys.last_x = phys.start_x;
        phys.start_offset = phys.offset;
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
        let width = phys.last_width.max(1.);
        let min_offset = -((self.count.saturating_sub(1)) as f32) * width;
        match ev.phase {
            PointerPhase::Down if ev.button == Some(PointerButton::Primary) || is_touch => {
                phys.pointer = Some(ev.properties.id);
                phys.start_x = ev.position.x as f32;
                phys.start_y = ev.position.y as f32;
                phys.last_x = phys.start_x;
                phys.start_offset = phys.offset;
                phys.last_move_time = Some(now);
                phys.velocity = 0.;
                phys.locked_horizontal = false;
                phys.dragging = true;
                EventResult::HANDLED
            }
            PointerPhase::Move if phys.pointer == Some(ev.properties.id) => {
                let x = ev.position.x as f32;
                let y = ev.position.y as f32;
                let dx = x - phys.start_x;
                let dy = y - phys.start_y;
                if !phys.locked_horizontal {
                    if dy.abs() > DRAG_THRESHOLD && dy.abs() > dx.abs() {
                        phys.pointer = None;
                        phys.dragging = false;
                        return EventResult::IGNORED;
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
                phys.offset = elastic(phys.start_offset + dx, min_offset, 0., width);
                EventResult::REBUILD
            }
            PointerPhase::Up if phys.pointer == Some(ev.properties.id) => {
                let was_locked = phys.locked_horizontal;
                phys.pointer = None;
                phys.dragging = false;
                phys.locked_horizontal = false;
                if !was_locked {
                    return EventResult::IGNORED;
                }
                let stale = phys
                    .last_move_time
                    .is_none_or(|t| now.saturating_sub(t) > STALE_VELOCITY);
                let v = if stale { 0. } else { phys.velocity };
                let projected = phys.offset + v * 0.3;
                let current_page = phys.target_page;
                let desired = ((-projected / width).round() as isize).clamp(
                    (current_page as isize - 1).max(0),
                    (current_page as isize + 1).min(self.count as isize - 1),
                ) as usize;
                phys.target_page = desired;
                phys.pending_page = Some(desired);
                phys.velocity = v;
                phys.last_time = Some(now);
                EventResult::REBUILD
            }
            PointerPhase::Cancel if phys.pointer == Some(ev.properties.id) => {
                phys.pointer = None;
                phys.dragging = false;
                phys.locked_horizontal = false;
                phys.velocity = 0.;
                phys.last_time = Some(now);
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}

struct PagerPageSpec {
    width: f32,
}

struct PagerPageWidget {
    width: f32,
    taffy_layout: super::super::flex::TaffyLayout,
}

impl WidgetSpec for PagerPageSpec {
    type Widget = PagerPageWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            PagerPageWidget {
                width: self.width,
                taffy_layout: super::super::flex::TaffyLayout::default(),
            },
            (),
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let dirty = if (w.width - self.width).abs() > 0.5 {
            w.width = self.width;
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        } else {
            DirtyFlags::empty()
        };
        (dirty, ())
    }
}

impl Widget for PagerPageWidget {
    fn taffy_style(&self) -> taffy::Style {
        let style = crate::BoxStyle {
            width: crate::Length::Px(self.width),
            height: crate::Length::Percent(100.),
            ..crate::BoxStyle::default()
        };
        style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.taffy_layout.run(self.taffy_style(), cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    crate::impl_widget_any!();
}
