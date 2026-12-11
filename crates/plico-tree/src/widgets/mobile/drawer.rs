//! Slide-in navigation drawer for `plico-tree` following MyGO `ui/mobile/drawer.go` (MIT).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use plico_renderer::{PointerButton, PointerPhase, PointerType, UiEvent};

pub use plico::widgets::mobile::DrawerOptions;

use super::CloseModalFlag;
use super::overlay::{ModalOverlay, PanelOrigin};
use super::slide_panel::{SlidePanel, SlidePanelKind, SlidePanelWidget, SlideState};
use super::spring::DragSpring;
use crate::widgets::column;
use crate::{EventCx, EventResult, Size, Ui, Widget};

const DEFAULT_WIDTH: f32 = 300.;
const DRAG_THRESHOLD: f32 = 6.;

/// Slide a modal navigation panel in from either edge.
#[rustfmt::skip]
pub fn drawer(
    ui: &mut Ui<'_>,
    open: &mut bool,
    label: &str,
    options: DrawerOptions,
    content: impl FnOnce(&mut Ui<'_>),
) {
    let now = ui.now();
    let reduce_motion = ui.display_preferences().reduce_motion;
    let [vw, vh] = ui.viewport_size();
    let safe = ui.safe_area();
    let width = if options.width > 0. { options.width } else { DEFAULT_WIDTH }.min(vw.max(1.));
    let end = options.end;

    ui.local(
        || Rc::new(RefCell::new(SlideState::new(DEFAULT_WIDTH))),
        |phys_rc, ui| {
            let close_flag = Rc::new(Cell::new(false));
            let visible = {
                let mut phys = phys_rc.borrow_mut();
                phys.sync(now, open, width, 0., false);
                if phys.step(DragSpring::DRAWER, now, reduce_motion) {
                    ui.request_animation_frame();
                }

                *open || phys.spring.position < width - 0.5
            };

            if !visible {
                return;
            }

            let offset = phys_rc.borrow().spring.position;
            let sign = if end { 1. } else { -1. };
            let tx = sign * offset;
            let scrim_alpha = (1. - (offset / width.max(1.)).clamp(0., 1.)) * 0.4;
            let base_left = if end { (vw - width).max(0.) } else { 0. };

            let (overlay_id, dismissed_by_overlay) = ui.widget(ModalOverlay::new([vw, vh], scrim_alpha, false,
                DrawerOrigin));
            ui.with_parent(overlay_id, |ui| {
                let panel_id = SlidePanel::new(
                    label,
                    Size::new(width, vh),
                    SlidePanelKind::Drawer(DrawerPanel {
                        base_left,
                        end,
                        physics: Rc::clone(phys_rc),
                    }),
                ).show(ui, tx, 0.);
                let flag_for_children = Rc::clone(&close_flag);
                ui.with_parent(panel_id, |ui| {
                    ui.provide(CloseModalFlag(flag_for_children), |ui| {
                        column().width_percent(100.).height_percent(100.).padding_top(safe.top)
                            .padding_bottom(safe.bottom).padding_left(if end { 0. } else { safe.left })
                            .padding_right(if end { safe.right } else { 0. }).show(ui, content);
                    });
                });
            });

            if dismissed_by_overlay || close_flag.get() {
                *open = false;
                let mut phys = phys_rc.borrow_mut();
                phys.close(now, width);
                ui.request_animation_frame();
                ui.request_rebuild();
            }
        },
    );
}

#[derive(Clone, Copy)]
struct DrawerOrigin;

impl PanelOrigin for DrawerOrigin {
    fn origin(self, panel: &dyn Widget, _: Size, _: Size) -> crate::Point {
        let x = panel
            .as_any()
            .downcast_ref::<SlidePanelWidget>()
            .map_or(0., SlidePanelWidget::left);
        crate::Point::new(x, 0.)
    }
}

pub(super) struct DrawerPanel {
    pub(super) base_left: f32,
    pub(super) end: bool,
    physics: Rc<RefCell<SlideState>>,
}

impl DrawerPanel {
    pub(super) fn observe_pointer_down(
        &mut self,
        cx: &mut EventCx<'_>,
        event: &plico_renderer::PointerEvent,
    ) {
        let mut physics = self.physics.borrow_mut();
        if !physics.drag.dragging {
            physics.begin_drag(event, cx.now(), event.position.x as f32, false);
        }
    }

    pub(super) fn on_event(
        &mut self,
        cx: &mut EventCx<'_>,
        event: &UiEvent,
        width: f32,
    ) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        let is_touch = ev.properties.pointer_type == PointerType::Touch;
        let now = cx.now();
        let sign = if self.end { 1. } else { -1. };
        let mut phys = self.physics.borrow_mut();
        match ev.phase {
            PointerPhase::Down if ev.button == Some(PointerButton::Primary) || is_touch => {
                phys.begin_drag(ev, now, ev.position.x as f32, true);
                EventResult::HANDLED
            }
            PointerPhase::Move if phys.drag.pointer == Some(ev.properties.id) => {
                let x = ev.position.x as f32;
                let y = ev.position.y as f32;
                let dx = x - phys.drag.start[0];
                let dy = y - phys.drag.start[1];
                if let Some(result) =
                    phys.drag
                        .wait_for_horizontal(dx, dy, is_touch, DRAG_THRESHOLD)
                {
                    return result;
                }
                if let Some(velocity) = phys.drag.sample(now, x, sign) {
                    phys.spring.velocity = velocity;
                }
                phys.spring.position = (phys.drag.start_position + dx * sign).clamp(0., width);
                EventResult::REBUILD
            }
            PointerPhase::Up if phys.drag.pointer == Some(ev.properties.id) => {
                let was_locked = phys.drag.end();
                if !was_locked {
                    phys.target = 0.;
                    phys.spring.last_time = Some(now);
                    return EventResult::REBUILD;
                }
                let v = phys.drag.release_velocity(now, phys.spring.velocity);
                let projected = phys.spring.position + v * 0.499;
                if projected >= width * 0.5 {
                    phys.dismiss_requested = true;
                    phys.target = width;
                } else {
                    phys.target = 0.;
                }
                phys.spring.velocity = v;
                phys.spring.last_time = Some(now);
                EventResult::REBUILD
            }
            PointerPhase::Cancel if phys.drag.pointer == Some(ev.properties.id) => {
                phys.drag.end();
                phys.target = 0.;
                phys.spring.velocity = 0.;
                phys.spring.last_time = Some(now);
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }
}
