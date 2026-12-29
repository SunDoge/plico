//! Horizontal swipe pager & page indicator dots for `plico-tree`
//! following MyGO `ui/mobile/pager.go` (MIT).

use std::{cell::RefCell, rc::Rc};

use crate::widget::prelude::*;
use plico::{Color, Position};

use super::spring::{DragMode, DragSpring, DragStep, elastic};
use crate::{
    Presentation,
    style::FlexDirection,
    widgets::{column, row},
};

#[derive(Default)]
struct PagerPhysics {
    /// Current horizontal offset in pixels (negative for later pages: `-index * width`).
    spring: DragSpring,
    target_page: usize,
    pending_page: Option<usize>,
    last_width: f32,
}

impl PagerPhysics {
    fn target_offset(&self) -> f32 {
        -(self.target_page as f32) * self.last_width
    }

    fn step(&mut self, now: Duration, reduce_motion: bool) -> bool {
        let target = self.target_offset();
        self.spring
            .step(DragSpring::STANDARD, now, target, reduce_motion)
    }
}

/// Swipeable horizontal page container. Only mounts pages near the active index.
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
    let reduce_motion = ui.reduced_motion();

    ui.local(
        || Rc::new(RefCell::new(PagerPhysics::default())),
        |phys_rc, ui| {
            let (offset, width) = {
                let mut phys = phys_rc.borrow_mut();
                if let Some(next_page) = phys.pending_page.take() {
                    let clamped = next_page.min(count - 1);
                    *selected = clamped;
                    phys.target_page = clamped;
                } else if !phys.spring.dragging && phys.target_page != *selected {
                    phys.target_page = *selected;
                    phys.spring.last_time = Some(now);
                }
                ui.request_animation_frame_if(phys.step(now, reduce_motion));
                (phys.spring.position, phys.last_width)
            };

            let active = *selected;
            let start = active.saturating_sub(1);
            let end = (active + 1).min(count - 1);

            let (pager_id, ()) = ui.widget(PagerWidget {
                label: label.to_owned(),
                count,
                physics: Rc::clone(phys_rc),
            });
            ui.with_parent(pager_id, |ui| {
                let page_w = if width > 0. { width } else { ui.viewport_size()[0].max(1.) };
                for i in start..=end {
                    let page_left = i as f32 * page_w + offset;
                    ui.keyed(i, |ui| {
                        let (slot_id, ()) = ui.widget(PagerPageWidget { width: page_w });
                        let pres = Presentation::default().translated(page_left, 0.);
                        if ui.tree.pod(slot_id).presentation != pres {
                            ui.tree.pod_mut(slot_id).presentation = pres;
                            ui.tree.mark_dirty(slot_id, DirtyFlags::ALL);
                        }
                        ui.with_parent(slot_id, |ui| render(ui, i));
                    });
                }
            });
        },
    );
}

/// Page indicator dots for `page_view`.
#[rustfmt::skip]
pub fn page_dots(ui: &mut Ui<'_>, selected: usize, count: usize) {
    row().gap(6.).center().width_full().show(ui, |ui| {
        for i in 0..count {
            let active = i == selected;
            column().key(i).size(if active { 8. } else { 6. }, if active { 8. } else { 6. }).radius(4.)
                .background(if active { Color::Accent } else { Color::Border }).show_empty(ui);
        }
    });
}

struct PagerWidget {
    label: String,
    count: usize,
    physics: Rc<RefCell<PagerPhysics>>,
}

impl WidgetSpec for PagerWidget {
    retain_fields!(Self {
        ACCESS => label;
        SYNC => count, physics;
    });
}

impl Widget for PagerWidget {
    fn taffy_style(&self) -> taffy::Style {
        let style = BoxStyle::default()
            .size_full()
            .clip(true)
            .position(Position::Relative);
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
                if !phys.spring.dragging {
                    phys.spring.position = -(phys.target_page as f32) * size.width;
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
        scene.push_clip(&Rect::new(0., 0., rect.width(), rect.height()));
        cx.paint_children(scene);
        scene.pop_layer();
    }

    crate::widget::capabilities!(interactive = true);

    fn gesture_axis(&self, _down: &plico_renderer::PointerEvent) -> Option<crate::GestureAxis> {
        Some(DragMode::Horizontal.axis().into())
    }

    fn observe_pointer_down(&mut self, ev: &plico_renderer::PointerEvent, at: Duration) {
        self.physics
            .borrow_mut()
            .spring
            .observe_down(ev, at, DragMode::Horizontal);
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        let now = cx.now();
        let phys = &mut *self.physics.borrow_mut();
        let width = phys.last_width.max(1.);
        let min_offset = -((self.count.saturating_sub(1)) as f32) * width;
        match phys.spring.pointer_step(ev, now, 1., DragMode::Horizontal) {
            DragStep::Respond(reply) => return reply,
            DragStep::Tap => return EventResult::IGNORED,
            DragStep::Move(offset) => {
                phys.spring.position = elastic(offset, min_offset, 0., width);
            }
            DragStep::Release(v) => {
                let projected = phys.spring.position + v * 0.3;
                let current_page = phys.target_page;
                let desired = ((-projected / width).round() as isize).clamp(
                    (current_page as isize - 1).max(0),
                    (current_page as isize + 1).min(self.count as isize - 1),
                ) as usize;
                phys.target_page = desired;
                phys.pending_page = Some(desired);
            }
            DragStep::Cancel => {}
        }
        EventResult::REBUILD
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(SemanticRole::Group, &self.label);
    }
}

struct PagerPageWidget {
    width: f32,
}

impl WidgetSpec for PagerPageWidget {
    crate::widget::mount_self!();

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let dirty = if (w.width - self.width).abs() > 0.5 {
            w.width = self.width;
            DirtyFlags::LAYOUT_PAINT
        } else {
            DirtyFlags::empty()
        };
        (dirty, ())
    }
}

impl Widget for PagerPageWidget {
    fn taffy_style(&self) -> taffy::Style {
        let style = BoxStyle::default().size(self.width, FULL);
        style.to_taffy_flex(FlexDirection::Column)
    }
}
