//! One-axis drag and spring motion for pressable layouts.
//! MyGO ui/{draggable,input,motion}.go (MIT, 2b2ff53d).
use crate::{Animation, SplitAxis, UiContext};

/// Pick the nearest resting offset. Equidistant offsets favor the first,
/// matching MyGO's Nearest. The offsets need not be sorted.
pub fn nearest_snap(points: &[f32]) -> impl Fn(f32) -> f32 + '_ {
    assert!(
        !points.is_empty() && points.iter().all(|p| p.is_finite()),
        "snap points must be nonempty and finite"
    );
    move |position| {
        points
            .iter()
            .copied()
            .min_by(|a, b| (a - position).abs().total_cmp(&(b - position).abs()))
            .unwrap()
    }
}

/// How far a pointer may pull a control past its travel limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragBounds {
    /// Stop at the bounds while dragged and while the release spring settles.
    Rigid,
    /// Rubber-band relative to the container's dimension.
    Elastic(f32),
}

fn component(axis: SplitAxis, [x, y]: [f32; 2]) -> f32 {
    match axis {
        SplitAxis::Horizontal => x,
        SplitAxis::Vertical => y,
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Press {
    offset: f32,
    caught: bool,
    dragged: bool,
}

/// Retained single-axis dragging and settling state. Store one per draggable
/// layout and register the same axis with [`crate::Layout::pointer_drag_axis`].
#[derive(Clone, Copy, Default, PartialEq)]
pub struct DragMotion {
    animation: Animation,
    shown: f32,
    press: Option<Press>,
    initialized: bool,
    moving: bool,
}

impl DragMotion {
    /// Change the settling animation without resetting the current drag.
    pub fn set_animation(&mut self, animation: Animation) {
        self.animation = animation;
    }

    pub fn shown(&self) -> f32 {
        self.shown
    }

    pub fn dragging(&self) -> bool {
        self.press.is_some_and(|press| press.dragged)
    }

    pub fn reset(&mut self, target: f32) {
        *self = Self {
            animation: self.animation,
            shown: target,
            ..Self::default()
        };
    }

    pub fn at_rest(&self) -> bool {
        self.press.is_none() && !self.moving
    }

    /// Update inside the matching layout's children. Writes the current offset
    /// while held and the chosen destination on release. The return value is
    /// the displayed offset, including any spring still settling.
    pub fn update(
        &mut self,
        cx: &mut UiContext,
        axis: SplitAxis,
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
                    let raw = press.offset + component(axis, point);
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
                    velocity = contact.map_or(0., |c| component(axis, c.velocity));
                    self.shown + 0.499 * velocity
                } else {
                    press.offset
                };
                *target = snap(projected.clamp(lo, hi));
            }
            self.press = None;
        }
        *target = target.clamp(lo, hi);
        let mut animation = self.animation;
        if velocity != 0. {
            animation.spring.velocity = velocity;
        }
        self.shown = cx.animate_to(KEY, *target, animation);
        if matches!(bounds, DragBounds::Rigid) {
            self.shown = self.shown.clamp(lo, hi);
        }
        self.moving = !cx.settled(KEY);
        self.shown
    }
}
