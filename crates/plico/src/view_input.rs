//! Focused keyboard and local pointer input for custom drawing surfaces.
use crate::KeyEvent;
use std::rc::Rc;

/// Events delivered to an opted-in view. Positions and scroll deltas are
/// logical pixels in the view's local coordinate system.
#[derive(Clone, Debug)]
pub enum ViewInput {
    /// A physical/logical keyboard transition, including releases and repeats.
    Key(KeyEvent),
    /// Pointer position and whether it lies over this view.
    PointerMove { point: [f32; 2], over: bool },
    /// Button 0 is primary, 1 secondary, 2 middle. Other buttons use None.
    PointerButton {
        point: [f32; 2],
        button: Option<usize>,
        down: bool,
    },
    /// Scroll in logical pixels, positive right and down.
    Wheel([f32; 2]),
    /// Native capture was cancelled. Release held pointer buttons.
    PointerCancel,
    /// Keyboard focus left this surface. Release held inputs.
    Blur,
}

/// Return true to consume the event or false to allow normal routing.
pub type ViewInputHandler = Rc<dyn Fn(ViewInput) -> bool>;
