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

impl DragBounds {
    fn apply(self, raw: f32, [lo, hi]: [f32; 2]) -> f32 {
        let clamped = raw.clamp(lo, hi);
        let over = raw - clamped;
        if let Self::Elastic(size) = self
            && size > 0.
        {
            return clamped + over.signum() * size * (1. - 1. / (over.abs() * 0.55 / size + 1.));
        }
        clamped
    }
}

/// Choose an entire point by Euclidean distance. Ties retain declaration order.
pub fn nearest_snap_point(points: &[[f32; 2]]) -> impl Fn([f32; 2]) -> [f32; 2] + '_ {
    assert!(
        !points.is_empty() && points.iter().flatten().all(|p| p.is_finite()),
        "snap points must be nonempty and finite"
    );
    move |[x, y]| {
        let distance =
            |p: &[f32; 2]| (f64::from(p[0]) - f64::from(x)).hypot(f64::from(p[1]) - f64::from(y));
        *points
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap()
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Press<const N: usize> {
    offset: [f32; N],
    caught: bool,
    dragged: bool,
}

/// Retained drag and spring state. Use one coordinate for an axis-constrained
/// layout and two for a layout registered with `pointer_drag_handle`.
#[derive(Clone, Copy, PartialEq)]
pub struct DragMotion<const N: usize = 1> {
    animation: Animation,
    shown: [f32; N],
    press: Option<Press<N>>,
    initialized: bool,
    moving: bool,
}

impl<const N: usize> Default for DragMotion<N> {
    fn default() -> Self {
        Self {
            animation: Animation::default(),
            shown: [0.; N],
            press: None,
            initialized: false,
            moving: false,
        }
    }
}

impl<const N: usize> DragMotion<N> {
    pub fn set_animation(&mut self, animation: Animation) {
        self.animation = animation;
    }
    pub fn dragging(&self) -> bool {
        self.press.is_some_and(|p| p.dragged)
    }
    pub fn at_rest(&self) -> bool {
        self.press.is_none() && !self.moving
    }

    fn sample<F: FnOnce([f32; N]) -> [f32; N]>(
        &mut self,
        cx: &mut UiContext,
        axes: [usize; N],
        target: &mut [f32; N],
        limits: [[f32; 2]; N],
        bounds: [DragBounds; N],
        snap: Option<F>,
    ) -> [f32; N] {
        let keys = axes.map(|axis| ["drag offset x", "drag offset y"][axis]);
        let clamp = |p: [f32; N]| std::array::from_fn(|i| p[i].clamp(limits[i][0], limits[i][1]));
        if !self.initialized {
            let start = clamp(*target);
            self.shown = std::array::from_fn(|i| cx.jump(keys[i], start[i]));
            self.initialized = true;
        }
        let down = cx.pressed();
        let released = cx.take_pointer_release().is_some();
        let contact = cx.drag_contact();
        if (down || released) && self.press.is_none() && contact.is_some() {
            self.press = Some(Press {
                offset: self.shown,
                caught: self.moving,
                dragged: false,
            });
            if self.moving {
                *target = self.shown;
            }
        }
        let mut velocity = [0.; N];
        if let Some(press) = &mut self.press {
            if let Some(c) = contact {
                press.dragged = c.dragged;
                if press.dragged {
                    self.shown = std::array::from_fn(|i| {
                        bounds[i].apply(press.offset[i] + c.delta[axes[i]], limits[i])
                    });
                    *target = self.shown;
                }
            }
            for (key, value) in keys.into_iter().zip(self.shown) {
                cx.jump(key, value);
            }
            if down {
                return self.shown;
            }
            if press.dragged || press.caught {
                let landing = if released { self.shown } else { press.offset };
                if released
                    && press.dragged
                    && let Some(c) = contact
                {
                    velocity = axes.map(|axis| c.velocity[axis]);
                }
                *target = if let Some(snap) = snap {
                    snap(clamp(std::array::from_fn(|i| {
                        landing[i] + 0.499 * velocity[i]
                    })))
                } else {
                    landing
                };
            }
            self.press = None;
        }
        *target = clamp(*target);
        self.shown = std::array::from_fn(|i| {
            let mut animation = self.animation;
            if velocity[i] != 0. {
                animation.spring.velocity = velocity[i];
            }
            let value = cx.animate_to(keys[i], target[i], animation);
            if matches!(bounds[i], DragBounds::Rigid) {
                value.clamp(limits[i][0], limits[i][1])
            } else {
                value
            }
        });
        self.moving = keys.into_iter().any(|key| !cx.settled(key));
        self.shown
    }
}

impl DragMotion<1> {
    pub fn shown(&self) -> f32 {
        self.shown[0]
    }
    pub fn reset(&mut self, target: f32) {
        *self = Self {
            animation: self.animation,
            shown: [target],
            ..Default::default()
        };
    }
    pub fn update(
        &mut self,
        cx: &mut UiContext,
        axis: SplitAxis,
        target: &mut f32,
        limits: [f32; 2],
        bounds: DragBounds,
        snap: impl FnOnce(f32) -> f32,
    ) -> f32 {
        let mut point = [*target];
        let shown = self.sample(
            cx,
            [usize::from(axis == SplitAxis::Vertical)],
            &mut point,
            [limits],
            [bounds],
            Some(|[x]: [f32; 1]| [snap(x)]),
        );
        *target = point[0];
        shown[0]
    }
}

impl DragMotion<2> {
    pub fn shown_point(&self) -> [f32; 2] {
        self.shown
    }
    /// Update inside a free drag handle. Limits are [min, max] for x, then y.
    /// With no snap function the destination is the clamped release position.
    pub fn update_point(
        &mut self,
        cx: &mut UiContext,
        target: &mut [f32; 2],
        limits: [[f32; 2]; 2],
        bounds: [DragBounds; 2],
        snap: Option<&dyn Fn([f32; 2]) -> [f32; 2]>,
    ) -> [f32; 2] {
        self.sample(cx, [0, 1], target, limits, bounds, snap)
    }
}
