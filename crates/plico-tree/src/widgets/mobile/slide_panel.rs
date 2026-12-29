//! Drawer and sheet share the same modal lifetime. Position increases toward
//! the closed edge, independent of the physical side on which the panel lives.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::widget::prelude::*;
use plico::Color;
use plico_renderer::PointerEvent;

use super::{
    CloseModalFlag,
    overlay::{ModalOverlay, Placement},
    spring::{DragMode, DragSpring, DragStep, nearest_stop},
};
use crate::{GestureAxis, Presentation, style::FlexDirection};

#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Side { end: bool },
    Bottom,
}

pub(super) struct Slide {
    edge: Edge,
    closed: f32,
    /// The first stop is the initial position. A drawer has only one.
    stops: Cow<'static, [f32]>,
    background: Color,
    locked: bool,
}

impl Slide {
    pub(super) fn drawer(width: f32, end: bool) -> Self {
        Self {
            edge: Edge::Side { end },
            closed: width,
            stops: Cow::Borrowed(&[0.]),
            background: Color::Surface,
            locked: false,
        }
    }

    pub(super) fn sheet(height: f32, tops: Vec<f32>, background: Color, locked: bool) -> Self {
        debug_assert!(!tops.is_empty());
        Self {
            edge: Edge::Bottom,
            closed: height,
            stops: Cow::Owned(tops),
            background,
            locked,
        }
    }

    fn mode(&self) -> DragMode {
        match self.edge {
            Edge::Side { .. } => DragMode::Horizontal,
            Edge::Bottom => DragMode::Sheet,
        }
    }

    fn sign(&self) -> f32 {
        if self.edge == (Edge::Side { end: false }) {
            -1.
        } else {
            1.
        }
    }

    fn highest(&self) -> f32 {
        self.stops.iter().copied().fold(self.closed, f32::min)
    }

    pub(super) fn show(
        self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        label: &str,
        content: impl FnOnce(&mut Ui<'_>),
    ) {
        let [vw, vh] = ui.viewport_size();
        let closed = self.closed;
        ui.local(
            || Rc::new(RefCell::new(Motion::default())),
            |motion, ui| {
                let Some(offset) = motion.borrow_mut().advance(ui, open, &self) else {
                    return;
                };
                let (placement, size, shift) = match self.edge {
                    Edge::Side { end } => (
                        if end {
                            Placement::TopRight
                        } else {
                            Placement::TopLeft
                        },
                        Size::new(closed, vh),
                        [self.sign() * offset, 0.],
                    ),
                    Edge::Bottom => {
                        let highest = self.highest();
                        let height = (vh - highest).max(120.).max(vh - offset);
                        (Placement::TopLeft, Size::new(vw, height), [0., offset])
                    }
                };

                let opacity = (1. - (offset / closed.max(1.)).clamp(0., 1.)) * 0.4;
                let locked = self.locked;
                let overlay = ModalOverlay::new([vw, vh], opacity, locked, placement);
                let (parent, dismissed) = ui.widget(overlay);
                let close = Rc::new(Cell::new(false));
                ui.with_parent(parent, |ui| {
                    let (id, ()) = ui.widget(Panel {
                        label: label.to_owned(),
                        size,
                        slide: self,
                        motion: Rc::clone(motion),
                    });
                    let pose = Presentation::default().translated(shift[0], shift[1]);
                    if ui.tree.pod(id).presentation != pose {
                        ui.tree.pod_mut(id).presentation = pose;
                        ui.tree.mark_dirty(id, DirtyFlags::ALL);
                    }
                    ui.with_parent(id, |ui| {
                        ui.provide(CloseModalFlag(Rc::clone(&close)), content)
                    });
                });
                // A child can explicitly dismiss even a locked sheet.
                if (dismissed && !locked) || close.get() {
                    *open = false;
                    let mut motion = motion.borrow_mut();
                    motion.was_open = false;
                    motion.spring.end();
                    motion.retarget(ui.now(), closed);
                    ui.request_animation_frame();
                    ui.request_rebuild();
                }
            },
        );
    }
}

#[derive(Default)]
struct Motion {
    spring: DragSpring,
    target: f32,
    was_open: bool,
    dismiss_requested: bool,
    detent: usize,
    insets: [f32; 3],
    mode: Option<DragMode>,
}

impl Motion {
    fn retarget(&mut self, now: Duration, target: f32) {
        self.target = target;
        self.spring.last_time = Some(now);
    }

    fn advance(&mut self, ui: &mut Ui<'_>, open: &mut bool, slide: &Slide) -> Option<f32> {
        let now = ui.now();
        if self.mode != Some(slide.mode()) {
            *self = Self {
                mode: Some(slide.mode()),
                ..Self::default()
            };
        }
        let closed = slide.closed;
        let safe = ui.safe_area();
        let insets = [closed, safe.top, safe.bottom];
        if *open && !self.was_open {
            self.detent = 0;
            self.spring.position = closed;
            self.spring.velocity = 0.;
            self.dismiss_requested = false;
            self.retarget(now, slide.stops[0]);
        } else if !*open && self.was_open {
            self.retarget(now, closed);
        } else if !*open && self.target != closed {
            // Preserve the visible extent when resizing during dismissal.
            self.spring.position += closed - self.target;
            self.target = closed;
        } else if *open
            && self.insets != insets
            && !self.spring.dragging
            && slide.edge == Edge::Bottom
        {
            self.retarget(now, self.stop(slide));
        }
        self.insets = insets;
        if std::mem::take(&mut self.dismiss_requested) && !slide.locked {
            *open = false;
            self.retarget(now, closed);
        }
        self.was_open = *open;
        let params = match slide.edge {
            Edge::Side { .. } => DragSpring::DRAWER,
            Edge::Bottom => DragSpring::STANDARD,
        };
        ui.request_animation_frame_if(self.spring.step(
            params,
            now,
            self.target,
            ui.reduced_motion(),
        ));
        (*open || self.spring.position < closed - 0.5).then_some(self.spring.position)
    }

    fn stop(&self, slide: &Slide) -> f32 {
        slide.stops[self.detent.min(slide.stops.len() - 1)]
    }

    fn release(&mut self, slide: &Slide, velocity: f32) {
        let position = self.spring.position;
        let stops = &slide.stops;
        self.dismiss_requested = match slide.edge {
            Edge::Side { .. } => position + velocity * 0.499 >= slide.closed * 0.5,
            Edge::Bottom => {
                let projected = position + velocity * 0.25;
                let lowest = stops.iter().copied().fold(0., f32::max);
                if !slide.locked && projected > (lowest + slide.closed) * 0.5 {
                    true
                } else {
                    self.detent = nearest_stop(stops, projected);
                    false
                }
            }
        };
        self.target = if self.dismiss_requested {
            slide.closed
        } else {
            stops[self.detent]
        };
    }
}

struct Panel {
    label: String,
    size: Size,
    slide: Slide,
    motion: Rc<RefCell<Motion>>,
}

impl Panel {
    fn box_style(&self) -> BoxStyle {
        BoxStyle::default()
            .size(self.size.width, self.size.height)
            .background(self.slide.background)
            .radius(if matches!(self.slide.edge, Edge::Side { .. }) {
                0.
            } else {
                16.
            })
    }
}

impl WidgetSpec for Panel {
    crate::widget::mount_self!();

    fn update(mut self, old: &mut Self) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        dirty |= DirtyFlags::ACCESS.only_if(self.label != old.label);
        dirty |= DirtyFlags::PAINT.only_if(self.slide.background != old.slide.background);
        if self.slide.edge != old.slide.edge
            || (self.slide.closed - old.slide.closed).abs() > 0.5
            || (self.size.width - old.size.width).abs() > 0.5
            || (self.size.height - old.size.height).abs() > 0.5
        {
            dirty |= DirtyFlags::ALL;
        } else {
            self.size = old.size;
            self.slide.closed = old.slide.closed;
        }
        *old = self;
        (dirty, ())
    }
}

impl Widget for Panel {
    fn taffy_style(&self) -> taffy::Style {
        self.box_style().to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, _: BoxConstraints) -> Size {
        cx.layout_children(self.taffy_style(), BoxConstraints::tight(self.size));
        self.size
    }

    crate::widget::impl_paint_box!(box_style());

    crate::widget::capabilities!(interactive = true);

    fn gesture_slop(&self, _: &PointerEvent) -> f64 {
        match self.slide.edge {
            Edge::Side { .. } => 6.,
            Edge::Bottom => f64::from(super::sheet::DRAG_THRESHOLD.next_up()),
        }
    }

    fn gesture_axis(&self, _: &PointerEvent) -> Option<GestureAxis> {
        Some(self.slide.mode().axis().into())
    }

    fn observe_pointer_down(&mut self, event: &PointerEvent, at: Duration) {
        self.motion
            .borrow_mut()
            .spring
            .observe_down(event, at, self.slide.mode());
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(ev) = event else {
            return EventResult::IGNORED;
        };
        let motion = &mut *self.motion.borrow_mut();
        let slide = &self.slide;
        let now = cx.now();
        match motion
            .spring
            .pointer_step(ev, now, slide.sign(), slide.mode())
        {
            DragStep::Respond(reply) => return reply,
            DragStep::Tap if slide.mode() == DragMode::Sheet => return EventResult::IGNORED,
            DragStep::Tap => motion.retarget(now, 0.),
            DragStep::Move(offset) => {
                motion.spring.position = offset.clamp(slide.highest(), slide.closed);
            }
            DragStep::Release(v) => motion.release(slide, v),
            DragStep::Cancel => motion.target = motion.stop(slide),
        }
        EventResult::REBUILD
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(SemanticRole::Dialog, &self.label);
    }
}
