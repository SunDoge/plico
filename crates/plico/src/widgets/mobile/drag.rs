//! One-axis draggable motion shared by the MyGO mobile ports.
//! MyGO ui/{draggable,input,motion}.go (MIT, 2b2ff53d).
use crate::{SpringOptions, UiContext};

#[derive(Clone, Copy)]
pub(super) enum DragAxis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy)]
pub(super) enum DragBounds {
    /// Stop at the bounds while dragged and while the release spring settles.
    Rigid,
    /// Rubber-band relative to the container's dimension.
    Elastic(f32),
}

impl DragAxis {
    fn component(self, [x, y]: [f32; 2]) -> f32 {
        match self {
            Self::Horizontal => x,
            Self::Vertical => y,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Press {
    offset: f32,
    caught: bool,
    dragged: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct DragMotion {
    shown: f32,
    press: Option<Press>,
    initialized: bool,
    moving: bool,
}

impl DragMotion {
    pub(super) fn reset(&mut self, target: f32) {
        *self = Self {
            shown: target,
            ..Self::default()
        };
    }

    pub(super) fn at_rest(&self) -> bool {
        self.press.is_none() && !self.moving
    }

    pub(super) fn update(
        &mut self,
        cx: &mut UiContext,
        axis: DragAxis,
        target: &mut f32,
        [lo, hi]: [f32; 2],
        bounds: DragBounds,
        snap: impl FnOnce(f32) -> f32,
    ) -> f32 {
        const KEY: &str = "drag offset";
        if !self.initialized {
            self.shown = cx.jump(KEY, target.clamp(lo, hi));
            self.initialized = true;
        }
        let down = cx.pressed();
        let released = cx.take_pointer_release();
        let contact = cx.drag_contact();
        if (down || released.is_some()) && self.press.is_none() && contact.is_some() {
            self.press = Some(Press {
                offset: self.shown,
                caught: self.moving,
                ..Default::default()
            });
        }
        let mut velocity = 0.;
        if let Some(press) = &mut self.press {
            if let Some(contact) = contact {
                let point = contact.delta;
                press.dragged = contact.dragged;
                if press.dragged {
                    let raw = press.offset + axis.component(point);
                    let clamped = raw.clamp(lo, hi);
                    let over = raw - clamped;
                    let band = if let DragBounds::Elastic(dimension) = bounds
                        && dimension > 0.
                    {
                        dimension * (1. - 1. / (over.abs() * 0.55 / dimension + 1.))
                    } else {
                        0.
                    };
                    self.shown = clamped + over.signum() * band;
                    *target = self.shown;
                }
            }
            cx.jump(KEY, self.shown);
            if down {
                return self.shown;
            }
            if press.dragged || press.caught {
                let projected = if released.is_some() {
                    velocity = contact.map_or(0., |c| axis.component(c.velocity));
                    self.shown + 0.499 * velocity
                } else {
                    press.offset
                };
                *target = snap(projected.clamp(lo, hi));
            }
            self.press = None;
        }
        *target = target.clamp(lo, hi);
        self.shown = cx.spring(
            KEY,
            *target,
            SpringOptions {
                velocity,
                ..Default::default()
            },
        );
        if matches!(bounds, DragBounds::Rigid) {
            self.shown = self.shown.clamp(lo, hi);
        }
        self.moving = !cx.settled(KEY);
        self.shown
    }
}
