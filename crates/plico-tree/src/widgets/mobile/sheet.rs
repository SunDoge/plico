//! Draggable bottom sheet & platform action sheet for `plico-tree`
//! following MyGO `ui/mobile/sheet.go` (MIT).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use kurbo::{Affine, Rect as KurboRect};
use peniko::Fill;
use plico::{Align, Color, Justify, Position};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, PointerType, SemanticNode, SemanticRole, UiEvent,
    platform::event::PointerId,
};

pub use plico::widgets::mobile::{ActionSheetOptions, SheetAction, SheetOptions};

use super::{CloseModalFlag, is_cupertino, resolve_look, with_look};
use crate::style::{FlexDirection, resolve_color};
use crate::widgets::{button_base, column, text};
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Presentation,
    Scene, Size, Ui, Widget, WidgetSpec,
};

const DRAG_THRESHOLD: f32 = 8.;
const STALE_VELOCITY: Duration = Duration::from_millis(50);

struct SheetPhysics {
    /// Top Y coordinate of the sheet in viewport pixels.
    top: f32,
    velocity: f32,
    target_top: f32,
    detent_index: usize,
    last_vh: f32,
    last_time: Option<Duration>,
    dragging: bool,
    pointer: Option<PointerId>,
    start_x: f32,
    start_y: f32,
    start_top: f32,
    last_y: f32,
    last_move_time: Option<Duration>,
    locked_vertical: bool,
    was_open: bool,
    dismiss_requested: bool,
}

impl Default for SheetPhysics {
    fn default() -> Self {
        Self {
            top: 800.,
            velocity: 0.,
            target_top: 800.,
            detent_index: 0,
            last_vh: 800.,
            last_time: None,
            dragging: false,
            pointer: None,
            start_x: 0.,
            start_y: 0.,
            start_top: 0.,
            last_y: 0.,
            last_move_time: None,
            locked_vertical: false,
            was_open: false,
            dismiss_requested: false,
        }
    }
}

impl SheetPhysics {
    fn at_rest(&self) -> bool {
        !self.dragging && (self.top - self.target_top).abs() < 0.25 && self.velocity.abs() < 1.0
    }

    fn step(&mut self, now: Duration, reduce_motion: bool) -> bool {
        if self.dragging {
            self.last_time = Some(now);
            return false;
        }
        if reduce_motion {
            self.top = self.target_top;
            self.velocity = 0.;
            self.last_time = None;
            return false;
        }
        let dt = self
            .last_time
            .replace(now)
            .map_or(0., |prev| now.saturating_sub(prev).as_secs_f32().min(0.05));
        if self.at_rest() {
            self.top = self.target_top;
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
                let acc = -k * (self.top - self.target_top) - c * self.velocity;
                self.velocity += acc * h;
                self.top += self.velocity * h;
                rem -= h;
            }
            if (self.top - self.target_top).abs() < 0.25 && self.velocity.abs() < 1.0 {
                self.top = self.target_top;
                self.velocity = 0.;
                self.last_time = None;
                return false;
            }
        }
        true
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
#[track_caller]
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
    let tops = detent_tops(options.detents, vh);
    let no_dismiss = options.no_dismiss;

    ui.local(
        || Rc::new(RefCell::new(SheetPhysics::default())),
        |phys_rc, ui| {
            let close_flag = Rc::new(Cell::new(false));
            let visible = {
                let mut phys = phys_rc.borrow_mut();
                if *open && !phys.was_open {
                    phys.detent_index = 0;
                    phys.top = vh;
                    phys.target_top = tops[0];
                    phys.velocity = 0.;
                    phys.last_time = Some(now);
                    phys.dismiss_requested = false;
                } else if !*open && phys.was_open {
                    phys.target_top = vh;
                    phys.last_time = Some(now);
                } else if *open && (phys.last_vh - vh).abs() > 0.5 && !phys.dragging {
                    let idx = phys.detent_index.min(tops.len() - 1);
                    phys.target_top = tops[idx];
                    phys.last_time = Some(now);
                }
                phys.last_vh = vh;
                phys.was_open = *open;

                if phys.dismiss_requested {
                    phys.dismiss_requested = false;
                    if !no_dismiss {
                        *open = false;
                        phys.was_open = false;
                        phys.target_top = vh;
                        phys.last_time = Some(now);
                    }
                }

                if phys.step(now, reduce_motion) {
                    ui.request_animation_frame();
                }

                *open || phys.top < vh - 0.5
            };

            if !visible {
                return;
            }

            let current_top = phys_rc.borrow().top;
            let max_height = (vh - tops.iter().copied().fold(vh, f32::min)).max(120.);
            let scrim_alpha = (1. - (current_top / vh.max(1.)).clamp(0., 1.)) * 0.4;

            let (overlay_id, dismissed_by_overlay) = ui.widget(SheetOverlaySpec {
                vw,
                vh,
                scrim_alpha,
                no_dismiss,
            });
            ui.with_parent(overlay_id, |ui| {
                let (panel_id, ()) = ui.widget(SheetPanelSpec {
                    label: label.to_owned(),
                    width: vw,
                    height: max_height.max(vh - current_top),
                    vh,
                    tops: tops.clone(),
                    no_dismiss,
                    physics: Rc::clone(phys_rc),
                });
                let pres = Presentation::default().translated(0., current_top);
                if ui.tree.pod(panel_id).presentation != pres {
                    ui.tree.pod_mut(panel_id).presentation = pres;
                    ui.tree.mark_dirty(panel_id, DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS);
                }
                let flag_for_children = Rc::clone(&close_flag);
                ui.with_parent(panel_id, |ui| {
                    with_look(ui, inherited, |ui| {
                        ui.provide(CloseModalFlag(flag_for_children), |ui| {
                            column().width_percent(100.).padding_top(12.).padding_bottom(safe.bottom.max(12.)).gap(8.)
                                .show(ui, content);
                        });
                    });
                });
            });

            if (dismissed_by_overlay && !no_dismiss) || close_flag.get() {
                *open = false;
                let mut phys = phys_rc.borrow_mut();
                phys.was_open = false;
                phys.dragging = false;
                phys.pointer = None;
                phys.locked_vertical = false;
                phys.target_top = vh;
                phys.last_time = Some(now);
                ui.request_animation_frame();
                ui.request_rebuild();
            }
        },
    );
}

/// Platform-styled list of actions and cancellation choices.
#[track_caller]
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

    let (overlay_id, dismissed_by_overlay) = ui.widget(SheetOverlaySpec {
        vw,
        vh,
        scrim_alpha: 0.4,
        no_dismiss: false,
    });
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

struct SheetOverlaySpec {
    vw: f32,
    vh: f32,
    scrim_alpha: f32,
    no_dismiss: bool,
}

struct SheetOverlayWidget {
    vw: f32,
    vh: f32,
    scrim_alpha: f32,
    no_dismiss: bool,
    dismissed: bool,
}

impl WidgetSpec for SheetOverlaySpec {
    type Widget = SheetOverlayWidget;
    type Response = bool;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SheetOverlayWidget {
                vw: self.vw,
                vh: self.vh,
                scrim_alpha: self.scrim_alpha,
                no_dismiss: self.no_dismiss,
                dismissed: false,
            },
            false,
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if (w.vw - self.vw).abs() > 0.5 || (w.vh - self.vh).abs() > 0.5 {
            w.vw = self.vw;
            w.vh = self.vh;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if (w.scrim_alpha - self.scrim_alpha).abs() > 1e-3 {
            w.scrim_alpha = self.scrim_alpha;
            dirty |= DirtyFlags::PAINT;
        }
        w.no_dismiss = self.no_dismiss;
        (dirty, std::mem::take(&mut w.dismissed))
    }
}

impl Widget for SheetOverlayWidget {
    fn is_overlay(&self) -> bool {
        true
    }

    fn is_modal(&self) -> bool {
        true
    }

    fn wants_window_keys(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, _constraints: BoxConstraints) -> Size {
        let size = Size::new(self.vw, self.vh);
        let child_constraints = BoxConstraints::loose(size);
        for child in cx.children() {
            let child_size = cx.layout_child(child, child_constraints);
            let is_action_panel = cx
                .tree
                .pod(child)
                .widget
                .as_deref()
                .is_some_and(|w| w.as_any().is::<ActionSheetPanelWidget>());
            let y = if is_action_panel {
                (self.vh - child_size.height).max(0.)
            } else {
                0.
            };
            cx.tree.set_child_origin(child, crate::Point::new(0., y));
        }
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let scrim =
            resolve_color(cx.theme(), Color::Literal(0x000000)).multiply_alpha(self.scrim_alpha);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            scrim,
            None,
            &KurboRect::new(0., 0., f64::from(self.vw), f64::from(self.vh)),
        );
        cx.paint_children(scene);
    }

    fn on_event(&mut self, _cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Pointer(ev)
                if ev.phase == PointerPhase::Down && ev.button == Some(PointerButton::Primary) =>
            {
                if !self.no_dismiss {
                    self.dismissed = true;
                    EventResult::REBUILD
                } else {
                    EventResult::HANDLED
                }
            }
            UiEvent::Key(ev) if ev.phase == KeyPhase::Down && ev.key == "Escape" => {
                if !self.no_dismiss {
                    self.dismissed = true;
                    EventResult::REBUILD
                } else {
                    EventResult::HANDLED
                }
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
    }

    crate::impl_widget_any!();
}

struct SheetPanelSpec {
    label: String,
    width: f32,
    height: f32,
    vh: f32,
    tops: Vec<f32>,
    no_dismiss: bool,
    physics: Rc<RefCell<SheetPhysics>>,
}

struct SheetPanelWidget {
    label: String,
    width: f32,
    height: f32,
    vh: f32,
    tops: Vec<f32>,
    no_dismiss: bool,
    physics: Rc<RefCell<SheetPhysics>>,
    taffy_layout: super::super::flex::TaffyLayout,
}

impl SheetPanelWidget {
    fn box_style(&self) -> crate::BoxStyle {
        crate::BoxStyle {
            width: crate::Length::Px(self.width),
            height: crate::Length::Px(self.height),
            background: Some(Color::Surface),
            radius: 16.,
            position: Position::Relative,
            ..crate::BoxStyle::default()
        }
    }
}

impl WidgetSpec for SheetPanelSpec {
    type Widget = SheetPanelWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SheetPanelWidget {
                label: self.label,
                width: self.width,
                height: self.height,
                vh: self.vh,
                tops: self.tops,
                no_dismiss: self.no_dismiss,
                physics: self.physics,
                taffy_layout: super::super::flex::TaffyLayout::default(),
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
        if (w.width - self.width).abs() > 0.5
            || (w.height - self.height).abs() > 0.5
            || (w.vh - self.vh).abs() > 0.5
        {
            w.width = self.width;
            w.height = self.height;
            w.vh = self.vh;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        w.tops = self.tops;
        w.no_dismiss = self.no_dismiss;
        w.physics = self.physics;
        (dirty, ())
    }
}

impl Widget for SheetPanelWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.box_style().to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, _constraints: BoxConstraints) -> Size {
        let tight = BoxConstraints::tight(Size::new(self.width, self.height));
        self.taffy_layout.run(self.taffy_style(), cx, tight);
        Size::new(self.width, self.height)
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
        if phys.dragging {
            return;
        }
        phys.pointer = Some(ev.properties.id);
        phys.start_x = ev.position.x as f32;
        phys.start_y = ev.position.y as f32;
        phys.last_y = phys.start_y;
        phys.start_top = phys.top;
        phys.last_move_time = Some(cx.now());
        phys.velocity = 0.;
        phys.locked_vertical = false;
        phys.dragging = false;
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        let is_touch = ev.properties.pointer_type == PointerType::Touch;
        let now = cx.now();
        let min_top = self.tops.iter().copied().fold(self.vh, f32::min);
        let mut phys = self.physics.borrow_mut();
        match ev.phase {
            PointerPhase::Down if ev.button == Some(PointerButton::Primary) || is_touch => {
                phys.pointer = Some(ev.properties.id);
                phys.start_x = ev.position.x as f32;
                phys.start_y = ev.position.y as f32;
                phys.last_y = phys.start_y;
                phys.start_top = phys.top;
                phys.last_move_time = Some(now);
                phys.velocity = 0.;
                phys.locked_vertical = false;
                phys.dragging = true;
                EventResult::HANDLED
            }
            PointerPhase::Move if phys.pointer == Some(ev.properties.id) => {
                let x = ev.position.x as f32;
                let y = ev.position.y as f32;
                let dx = x - phys.start_x;
                let dy = y - phys.start_y;
                if !phys.locked_vertical {
                    if dx.abs() > DRAG_THRESHOLD && dx.abs() > dy.abs() {
                        phys.pointer = None;
                        phys.dragging = false;
                        return EventResult::IGNORED;
                    }
                    if dy.abs() > DRAG_THRESHOLD {
                        phys.locked_vertical = true;
                        phys.dragging = true;
                    } else {
                        return if phys.dragging {
                            EventResult::HANDLED
                        } else {
                            EventResult::IGNORED
                        };
                    }
                }
                if let Some(prev_t) = phys.last_move_time {
                    let dt = now.saturating_sub(prev_t).as_secs_f32();
                    if dt > 1e-4 {
                        phys.velocity = (y - phys.last_y) / dt;
                    }
                }
                phys.last_y = y;
                phys.last_move_time = Some(now);
                phys.top = (phys.start_top + dy).clamp(min_top, self.vh);
                EventResult::REBUILD
            }
            PointerPhase::Up if phys.pointer == Some(ev.properties.id) => {
                let was_locked = phys.locked_vertical;
                phys.pointer = None;
                phys.dragging = false;
                phys.locked_vertical = false;
                if !was_locked {
                    return EventResult::IGNORED;
                }
                let stale = phys
                    .last_move_time
                    .is_none_or(|t| now.saturating_sub(t) > STALE_VELOCITY);
                let v = if stale { 0. } else { phys.velocity };
                let projected = phys.top + v * 0.25;
                let lowest_detent = self.tops.iter().copied().fold(0.0_f32, f32::max);
                if !self.no_dismiss && projected > (lowest_detent + self.vh) * 0.5 {
                    phys.dismiss_requested = true;
                    phys.target_top = self.vh;
                } else {
                    let mut best_i = 0;
                    let mut best_dist = (projected - self.tops[0]).abs();
                    for (i, &t) in self.tops.iter().enumerate().skip(1) {
                        let d = (projected - t).abs();
                        if d < best_dist {
                            best_i = i;
                            best_dist = d;
                        }
                    }
                    phys.detent_index = best_i;
                    phys.target_top = self.tops[best_i];
                }
                phys.velocity = v;
                phys.last_time = Some(now);
                EventResult::REBUILD
            }
            PointerPhase::Cancel if phys.pointer == Some(ev.properties.id) => {
                phys.pointer = None;
                phys.dragging = false;
                phys.locked_vertical = false;
                let idx = phys.detent_index.min(self.tops.len() - 1);
                phys.target_top = self.tops[idx];
                phys.velocity = 0.;
                phys.last_time = Some(now);
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Dialog;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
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
    taffy_layout: super::super::flex::TaffyLayout,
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
                taffy_layout: super::super::flex::TaffyLayout::default(),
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
        if (w.width - self.width).abs() > 0.5
            || (w.vh - self.vh).abs() > 0.5
            || (w.bottom_inset - self.bottom_inset).abs() > 0.5
        {
            w.width = self.width;
            w.vh = self.vh;
            w.bottom_inset = self.bottom_inset;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS;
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
        self.taffy_layout.run(self.taffy_style(), cx, loose)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    fn interactive(&self) -> bool {
        true
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Dialog;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}
