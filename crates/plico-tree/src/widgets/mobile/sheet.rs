//! Draggable bottom sheet & platform action sheet for `plico-tree`
//! following MyGO `ui/mobile/sheet.go` (MIT).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use plico::{Align, Color, Justify};
use plico_renderer::{PointerPhase, SemanticNode, SemanticRole, UiEvent};

pub use plico::widgets::mobile::{ActionSheetOptions, SheetAction, SheetOptions};

use super::overlay::{ModalOverlay, PanelOrigin};
use super::slide_panel::{SlidePanel, SlidePanelKind, SlideState};
use super::spring::{DragSpring, nearest_stop, primary_or_touch};
use super::{CloseModalFlag, is_cupertino, resolve_look, with_look};
use crate::style::FlexDirection;
use crate::widgets::{button_base, column, text};
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, Size, Ui, Widget,
    WidgetSpec,
};

pub(super) const DRAG_THRESHOLD: f32 = 8.;

struct SheetPhysics {
    slide: SlideState,
    detent_index: usize,
    last_insets: [f32; 3],
}

impl Default for SheetPhysics {
    fn default() -> Self {
        Self {
            slide: SlideState::new(800.),
            detent_index: 0,
            last_insets: [0.; 3],
        }
    }
}

fn detent_tops(detents: &[f32], vh: f32) -> Vec<f32> {
    if detents.is_empty() {
        vec![vh * 0.5]
    } else {
        detents
            .iter()
            .map(|&frac| (vh * (1. - frac.clamp(0.1, 0.98))).max(0.))
            .collect()
    }
}

/// Draggable bottom sheet with configurable detents and optional dismissal lock.
#[rustfmt::skip]
pub fn sheet(
    ui: &mut Ui<'_>,
    open: &mut bool,
    label: &str,
    options: SheetOptions<'_>,
    content: impl FnOnce(&mut Ui<'_>),
) {
    let now = ui.now();
    let reduce_motion = ui.display_preferences().reduce_motion;
    let [vw, vh] = ui.viewport_size();
    let safe = ui.safe_area();
    let inherited = resolve_look(ui, options.look);
    let mut tops = detent_tops(options.detents, vh);
    // The bottom safe area includes the software keyboard. Keep the requested
    // content height above it, stopping below the status bar.
    for top in &mut tops {
        *top = (*top - safe.bottom).max(safe.top);
    }
    let insets = [vh, safe.top, safe.bottom];
    let no_dismiss = options.no_dismiss;

    ui.local(
        || Rc::new(RefCell::new(SheetPhysics::default())),
        |phys_rc, ui| {
            let close_flag = Rc::new(Cell::new(false));
            let visible = {
                let mut phys = phys_rc.borrow_mut();
                if *open && !phys.slide.was_open {
                    phys.detent_index = 0;
                } else if *open && phys.last_insets != insets && !phys.slide.drag.dragging {
                    phys.slide.target = tops[phys.detent_index.min(tops.len() - 1)];
                    phys.slide.spring.last_time = Some(now);
                }
                phys.last_insets = insets;
                phys.slide.sync(now, open, vh, tops[0], no_dismiss);
                if phys.slide.step(DragSpring::STANDARD, now, reduce_motion) {
                    ui.request_animation_frame();
                }

                *open || phys.slide.spring.position < vh - 0.5
            };

            if !visible {
                return;
            }

            let current_top = phys_rc.borrow().slide.spring.position;
            let max_height = (vh - tops.iter().copied().fold(vh, f32::min)).max(120.);
            let scrim_alpha = (1. - (current_top / vh.max(1.)).clamp(0., 1.)) * 0.4;

            let (overlay_id, dismissed_by_overlay) = ui.widget(ModalOverlay::new([vw, vh], scrim_alpha, no_dismiss,
                SheetOrigin));
            ui.with_parent(overlay_id, |ui| {
                let panel_id = SlidePanel::new(
                    label,
                    Size::new(vw, max_height.max(vh - current_top)),
                    SlidePanelKind::Sheet(SheetPanel {
                        vh,
                        background: options.background.unwrap_or(Color::Surface),
                        tops: tops.clone(),
                        no_dismiss,
                        physics: Rc::clone(phys_rc),
                    }),
                ).show(ui, 0., current_top);
                let flag_for_children = Rc::clone(&close_flag);
                ui.with_parent(panel_id, |ui| {
                    with_look(ui, inherited, |ui| {
                        ui.provide(CloseModalFlag(flag_for_children), |ui| {
                            column().width_percent(100.).padding_top(12.).padding_bottom(safe.bottom.max(12.)).gap(8.)
                                .show(ui, |ui| {
                                if !options.no_grabber {
                                    grabber(ui);
                                }
                                content(ui);
                            });
                        });
                    });
                });
            });

            if (dismissed_by_overlay && !no_dismiss) || close_flag.get() {
                *open = false;
                let mut phys = phys_rc.borrow_mut();
                phys.slide.close(now, vh);
                ui.request_animation_frame();
                ui.request_rebuild();
            }
        },
    );
}

fn grabber(ui: &mut Ui<'_>) {
    crate::widgets::row().width_full().center().show(ui, |ui| {
        crate::widgets::box_()
            .width(32.)
            .capsule(4.)
            .background(Color::Muted)
            .show(ui);
    });
}

/// Platform-styled list of actions and cancellation choices.
#[rustfmt::skip]
pub fn action_sheet(
    ui: &mut Ui<'_>,
    open: &mut bool,
    actions: &[SheetAction<'_>],
    options: ActionSheetOptions<'_>,
) -> Option<usize> {
    if !*open {
        return None;
    }
    let [vw, vh] = ui.viewport_size();
    let safe = ui.safe_area();
    let apple = is_cupertino(ui, options.look);
    let row_height = if apple { 57. } else { 52. };
    let title = if options.title.is_empty() { "Actions" } else { options.title };
    let cancel_label = if options.cancel.is_empty() { "Cancel" } else { options.cancel };

    let mut chosen: Option<usize> = None;
    let mut close_requested = false;

    let (overlay_id, dismissed_by_overlay) =
        ui.widget(ModalOverlay::new([vw, vh], 0.4, false, SheetOrigin));
    ui.with_parent(overlay_id, |ui| {
        let (panel_id, ()) = ui.widget(ActionSheetPanelSpec {
            label: title.to_owned(),
            width: vw,
            vh,
            bottom_inset: safe.bottom,
        });
        ui.with_parent(panel_id, |ui| {
            column().width_percent(100.).padding_x(if apple { 8. } else { 0. }).padding_top(8.)
                .padding_bottom(safe.bottom + if apple { 8. } else { 0. }).gap(8.).show(ui, |ui| {
                column().width_percent(100.).background(Color::Surface).radius(if apple { 14. } else { 16. })
                    .clip(true).show(ui, |ui| {
                    if !options.title.is_empty() || (apple && !options.message.is_empty()) {
                        column().width_percent(100.).padding(14.).gap(4.)
                            .align(if apple { Align::Center } else { Align::Start }).show(ui, |ui| {
                            if !options.title.is_empty() {
                                text(options.title).font_size(14.).weight(600).color(Color::Muted).show(ui);
                            }
                            if apple && !options.message.is_empty() {
                                text(options.message).font_size(13.).color(Color::Muted).show(ui);
                            }
                        });
                    }
                    for (i, action) in actions.iter().enumerate() {
                        let color = if action.disabled {
                            Color::Muted
                        } else if action.destructive { Color::Danger } else { Color::Foreground };
                        let resp = button_base(action.label).key(i).disabled(action.disabled)
                            .width_percent(100.).height(row_height).padding_x(16.).align(Align::Center)
                            .justify(if apple { Justify::Center } else { Justify::Start })
                            .show_children(ui, |ui| {
                            text(action.label).font_size(17.).color(color).show(ui);
                        }).response;
                        if resp.clicked() && !action.disabled {
                            chosen = Some(i);
                            close_requested = true;
                        }
                    }
                });
                if apple {
                    let resp = button_base(cancel_label).width_percent(100.).height(row_height).radius(14.)
                        .background(Color::Surface).align(Align::Center).justify(Justify::Center)
                        .show_children(ui, |ui| {
                        text(cancel_label).font_size(17.).weight(600).color(Color::Accent).show(ui);
                    }).response;
                    if resp.clicked() {
                        close_requested = true;
                    }
                }
            });
        });
    });

    if dismissed_by_overlay || close_requested {
        *open = false;
        ui.request_rebuild();
    }
    chosen
}

#[derive(Clone, Copy)]
struct SheetOrigin;

impl PanelOrigin for SheetOrigin {
    fn origin(self, panel: &dyn Widget, viewport: Size, size: Size) -> crate::Point {
        let y = if panel.as_any().is::<ActionSheetPanelWidget>() {
            (viewport.height - size.height).max(0.)
        } else {
            0.
        };
        crate::Point::new(0., y)
    }
}

pub(super) struct SheetPanel {
    pub(super) vh: f32,
    pub(super) background: Color,
    tops: Vec<f32>,
    no_dismiss: bool,
    physics: Rc<RefCell<SheetPhysics>>,
}

impl SheetPanel {
    pub(super) fn observe_pointer_down(
        &mut self,
        cx: &mut EventCx<'_>,
        event: &plico_renderer::PointerEvent,
    ) {
        let mut physics = self.physics.borrow_mut();
        if !physics.slide.drag.dragging {
            physics
                .slide
                .begin_drag(event, cx.now(), event.position.y as f32, false);
        }
    }

    pub(super) fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        let now = cx.now();
        let min_top = self.tops.iter().copied().fold(self.vh, f32::min);
        let mut phys = self.physics.borrow_mut();
        match ev.phase {
            PointerPhase::Down if primary_or_touch(ev) => {
                phys.slide.begin_drag(ev, now, ev.position.y as f32, true);
                EventResult::HANDLED
            }
            PointerPhase::Move if phys.slide.drag.pointer == Some(ev.properties.id) => {
                let x = ev.position.x as f32;
                let y = ev.position.y as f32;
                let dx = x - phys.slide.drag.start[0];
                let dy = y - phys.slide.drag.start[1];
                if !phys.slide.drag.locked {
                    if dx.abs() > DRAG_THRESHOLD && dx.abs() > dy.abs() {
                        phys.slide.drag.pointer = None;
                        phys.slide.drag.dragging = false;
                        return EventResult::IGNORED;
                    }
                    if dy.abs() > DRAG_THRESHOLD {
                        phys.slide.drag.locked = true;
                        phys.slide.drag.dragging = true;
                    } else {
                        return if phys.slide.drag.dragging {
                            EventResult::HANDLED
                        } else {
                            EventResult::IGNORED
                        };
                    }
                }
                if let Some(velocity) = phys.slide.drag.sample(now, y, 1.) {
                    phys.slide.spring.velocity = velocity;
                }
                phys.slide.spring.position =
                    (phys.slide.drag.start_position + dy).clamp(min_top, self.vh);
                EventResult::REBUILD
            }
            PointerPhase::Up if phys.slide.drag.pointer == Some(ev.properties.id) => {
                let was_locked = phys.slide.drag.end();
                if !was_locked {
                    return EventResult::IGNORED;
                }
                let v = phys
                    .slide
                    .drag
                    .release_velocity(now, phys.slide.spring.velocity);
                let projected = phys.slide.spring.position + v * 0.25;
                let lowest_detent = self.tops.iter().copied().fold(0.0_f32, f32::max);
                if !self.no_dismiss && projected > (lowest_detent + self.vh) * 0.5 {
                    phys.slide.dismiss_requested = true;
                    phys.slide.target = self.vh;
                } else {
                    let best_i = nearest_stop(&self.tops, projected);
                    phys.detent_index = best_i;
                    phys.slide.target = self.tops[best_i];
                }
                phys.slide.spring.start_settle(now, v);
                EventResult::REBUILD
            }
            PointerPhase::Cancel if phys.slide.drag.pointer == Some(ev.properties.id) => {
                phys.slide.drag.end();
                let idx = phys.detent_index.min(self.tops.len() - 1);
                phys.slide.target = self.tops[idx];
                phys.slide.spring.start_settle(now, 0.);
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }
}

struct ActionSheetPanelSpec {
    label: String,
    width: f32,
    vh: f32,
    bottom_inset: f32,
}

struct ActionSheetPanelWidget {
    label: String,
    width: f32,
    vh: f32,
    bottom_inset: f32,
}

impl ActionSheetPanelWidget {
    fn box_style(&self) -> crate::BoxStyle {
        crate::BoxStyle {
            width: crate::Length::Px(self.width),
            ..crate::BoxStyle::default()
        }
    }
}

impl WidgetSpec for ActionSheetPanelSpec {
    type Widget = ActionSheetPanelWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            ActionSheetPanelWidget {
                label: self.label,
                width: self.width,
                vh: self.vh,
                bottom_inset: self.bottom_inset,
            },
            (),
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        dirty.update(&mut w.label, self.label, DirtyFlags::ACCESS);
        if (w.width - self.width).abs() > 0.5
            || (w.vh - self.vh).abs() > 0.5
            || (w.bottom_inset - self.bottom_inset).abs() > 0.5
        {
            w.width = self.width;
            w.vh = self.vh;
            w.bottom_inset = self.bottom_inset;
            dirty |= DirtyFlags::ALL;
        }
        (dirty, ())
    }
}

impl Widget for ActionSheetPanelWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.box_style().to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let loose = BoxConstraints {
            min: Size::new(self.width, 0.),
            max: Size::new(self.width, constraints.max.height),
        };
        cx.layout_children(self.taffy_style(), loose)
    }

    crate::widget::impl_paint_children!();

    crate::widget::capabilities!(interactive = true);

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Dialog;
        node.label = Some(self.label.clone());
    }
}
