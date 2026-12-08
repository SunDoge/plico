//! One-axis drag and spring motion for pressable layouts.
//! MyGO ui/{draggable,input,motion}.go (MIT, 2b2ff53d).
use crate::Animation;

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
}

impl DragMotion<2> {
    pub fn shown_point(&self) -> [f32; 2] {
        self.shown
    }
}
