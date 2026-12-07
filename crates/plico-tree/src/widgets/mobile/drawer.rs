//! Slide-in navigation drawer for `plico-tree` following MyGO `ui/mobile/drawer.go` (MIT).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use kurbo::{Affine, Rect as KurboRect};
use peniko::Fill;
use plico::{Color, Position};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, PointerType, SemanticNode, SemanticRole, UiEvent,
    platform::event::PointerId,
};

pub use plico::widgets::mobile::DrawerOptions;

use super::CloseModalFlag;
use crate::style::{FlexDirection, resolve_color};
use crate::widgets::column;
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Presentation,
    Scene, Size, Ui, Widget, WidgetSpec,
};

const DEFAULT_WIDTH: f32 = 300.;
const DRAG_THRESHOLD: f32 = 6.;
const STALE_VELOCITY: Duration = Duration::from_millis(50);

struct DrawerPhysics {
    /// Progress offset in pixels along the closing direction: 0 = fully open, width = fully closed.
    offset: f32,
    velocity: f32,
    target: f32,
    last_time: Option<Duration>,
    dragging: bool,
    pointer: Option<PointerId>,
    start_x: f32,
    start_y: f32,
    start_offset: f32,
    last_x: f32,
    last_move_time: Option<Duration>,
    locked_horizontal: bool,
    was_open: bool,
    dismiss_requested: bool,
    width: f32,
}

impl Default for DrawerPhysics {
    fn default() -> Self {
        Self {
            offset: DEFAULT_WIDTH,
            velocity: 0.,
            target: DEFAULT_WIDTH,
            last_time: None,
            dragging: false,
            pointer: None,
            start_x: 0.,
            start_y: 0.,
            start_offset: 0.,
            last_x: 0.,
            last_move_time: None,
            locked_horizontal: false,
            was_open: false,
            dismiss_requested: false,
            width: DEFAULT_WIDTH,
        }
    }
}

impl DrawerPhysics {
    fn at_rest(&self) -> bool {
        !self.dragging && (self.offset - self.target).abs() < 0.25 && self.velocity.abs() < 1.0
    }

    fn step(&mut self, now: Duration, reduce_motion: bool) -> bool {
        if self.dragging {
            self.last_time = Some(now);
            return false;
        }
        if reduce_motion {
            self.offset = self.target;
            self.velocity = 0.;
            self.last_time = None;
            return false;
        }
        let dt = self
            .last_time
            .replace(now)
            .map_or(0., |prev| now.saturating_sub(prev).as_secs_f32().min(0.05));
        if self.at_rest() {
            self.offset = self.target;
            self.velocity = 0.;
            self.last_time = None;
            return false;
        }
        if dt > 0. {
            let k = 220.0_f32;
            let c = 29.0_f32;
            let mut rem = dt;
            let sub = 1. / 240.;
            while rem > 0. {
                let h = rem.min(sub);
                let acc = -k * (self.offset - self.target) - c * self.velocity;
                self.velocity += acc * h;
                self.offset += self.velocity * h;
                rem -= h;
            }
            if (self.offset - self.target).abs() < 0.25 && self.velocity.abs() < 1.0 {
                self.offset = self.target;
                self.velocity = 0.;
                self.last_time = None;
                return false;
            }
        }
        true
    }
}

/// Slide a modal navigation panel in from either edge.
#[track_caller]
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
        || Rc::new(RefCell::new(DrawerPhysics::default())),
        |phys_rc, ui| {
            let close_flag = Rc::new(Cell::new(false));
            let visible = {
                let mut phys = phys_rc.borrow_mut();
                phys.width = width;
                if *open && !phys.was_open {
                    phys.offset = width;
                    phys.target = 0.;
                    phys.velocity = 0.;
                    phys.last_time = Some(now);
                    phys.dismiss_requested = false;
                } else if !*open && phys.was_open {
                    phys.target = width;
                    phys.last_time = Some(now);
                }
                phys.was_open = *open;

                if phys.dismiss_requested {
                    phys.dismiss_requested = false;
                    *open = false;
                    phys.was_open = false;
                    phys.target = width;
                    phys.last_time = Some(now);
                }

                if phys.step(now, reduce_motion) {
                    ui.request_animation_frame();
                }

                *open || phys.offset < width - 0.5
            };

            if !visible {
                return;
            }

            let offset = phys_rc.borrow().offset;
            let sign = if end { 1. } else { -1. };
            let tx = sign * offset;
            let scrim_alpha = (1. - (offset / width.max(1.)).clamp(0., 1.)) * 0.4;
            let base_left = if end { (vw - width).max(0.) } else { 0. };

            let (overlay_id, dismissed_by_overlay) = ui.widget(DrawerOverlaySpec {
                vw,
                vh,
                scrim_alpha,
            });
            ui.with_parent(overlay_id, |ui| {
                let (panel_id, ()) = ui.widget(DrawerPanelSpec {
                    label: label.to_owned(),
                    width,
                    height: vh,
                    base_left,
                    end,
                    physics: Rc::clone(phys_rc),
                });
                let pres = Presentation::default().translated(tx, 0.);
                if ui.tree.pod(panel_id).presentation != pres {
                    ui.tree.pod_mut(panel_id).presentation = pres;
                    ui.tree.mark_dirty(panel_id, DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS);
                }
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
                phys.was_open = false;
                phys.dragging = false;
                phys.pointer = None;
                phys.locked_horizontal = false;
                phys.target = width;
                phys.last_time = Some(now);
                ui.request_animation_frame();
                ui.request_rebuild();
            }
        },
    );
}

struct DrawerOverlaySpec {
    vw: f32,
    vh: f32,
    scrim_alpha: f32,
}

struct DrawerOverlayWidget {
    vw: f32,
    vh: f32,
    scrim_alpha: f32,
    dismissed: bool,
}

impl WidgetSpec for DrawerOverlaySpec {
    type Widget = DrawerOverlayWidget;
    type Response = bool;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            DrawerOverlayWidget {
                vw: self.vw,
                vh: self.vh,
                scrim_alpha: self.scrim_alpha,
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
        (dirty, std::mem::take(&mut w.dismissed))
    }
}

impl Widget for DrawerOverlayWidget {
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
            let x = cx
                .tree
                .pod(child)
                .widget
                .as_deref()
                .and_then(|w| w.as_any().downcast_ref::<DrawerPanelWidget>())
                .map_or(0., |p| p.base_left);
            cx.tree.set_child_origin(child, crate::Point::new(x, 0.));
            let _ = child_size;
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
                self.dismissed = true;
                EventResult::REBUILD
            }
            UiEvent::Key(ev) if ev.phase == KeyPhase::Down && ev.key == "Escape" => {
                self.dismissed = true;
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
    }

    crate::impl_widget_any!();
}

struct DrawerPanelSpec {
    label: String,
    width: f32,
    height: f32,
    base_left: f32,
    end: bool,
    physics: Rc<RefCell<DrawerPhysics>>,
}

struct DrawerPanelWidget {
    label: String,
    width: f32,
    height: f32,
    base_left: f32,
    end: bool,
    physics: Rc<RefCell<DrawerPhysics>>,
    taffy_layout: super::super::flex::TaffyLayout,
}

impl DrawerPanelWidget {
    fn box_style(&self) -> crate::BoxStyle {
        let mut style = crate::BoxStyle::default();
        style.width = crate::Length::Px(self.width);
        style.height = crate::Length::Px(self.height);
        style.background = Some(Color::Surface);
        style.position = Position::Relative;
        style
    }
}

impl WidgetSpec for DrawerPanelSpec {
    type Widget = DrawerPanelWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            DrawerPanelWidget {
                label: self.label,
                width: self.width,
                height: self.height,
                base_left: self.base_left,
                end: self.end,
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
            || (w.base_left - self.base_left).abs() > 0.5
            || w.end != self.end
        {
            w.width = self.width;
            w.height = self.height;
            w.base_left = self.base_left;
            w.end = self.end;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        w.physics = self.physics;
        (dirty, ())
    }
}

impl Widget for DrawerPanelWidget {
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
        let sign = if self.end { 1. } else { -1. };
        let mut phys = self.physics.borrow_mut();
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
                        phys.velocity = (x - phys.last_x) * sign / dt;
                    }
                }
                phys.last_x = x;
                phys.last_move_time = Some(now);
                phys.offset = (phys.start_offset + dx * sign).clamp(0., self.width);
                EventResult::REBUILD
            }
            PointerPhase::Up if phys.pointer == Some(ev.properties.id) => {
                let was_locked = phys.locked_horizontal;
                phys.pointer = None;
                phys.dragging = false;
                phys.locked_horizontal = false;
                if !was_locked {
                    phys.target = 0.;
                    phys.last_time = Some(now);
                    return EventResult::REBUILD;
                }
                let stale = phys
                    .last_move_time
                    .is_none_or(|t| now.saturating_sub(t) > STALE_VELOCITY);
                let v = if stale { 0. } else { phys.velocity };
                let projected = phys.offset + v * 0.499;
                if projected >= self.width * 0.5 {
                    phys.dismiss_requested = true;
                    phys.target = self.width;
                } else {
                    phys.target = 0.;
                }
                phys.velocity = v;
                phys.last_time = Some(now);
                EventResult::REBUILD
            }
            PointerPhase::Cancel if phys.pointer == Some(ev.properties.id) => {
                phys.pointer = None;
                phys.dragging = false;
                phys.locked_horizontal = false;
                phys.target = 0.;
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
