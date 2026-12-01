//! Localized gesture input delivered to a layout in event order.
use crate::{Engine, Entity, UiContext};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GestureInput {
    /// Relative magnification and clockwise rotation (radians) about a point in local DIPs.
    Zoom {
        point: [f32; 2],
        scale: f32,
        rotation: f32,
    },
    /// Scroll delta in local DIPs. Positive moves the content left/up.
    Pan { delta: [f32; 2] },
    /// Position in the receiving layout's local DIPs.
    DoubleTap { point: [f32; 2] },
}

impl Engine {
    #[doc(hidden)]
    pub fn has_gesture_inputs(&self) -> bool {
        self.gesture_inputs != 0
    }

    #[doc(hidden)]
    pub fn queue_gesture(&mut self, owner: Entity, input: GestureInput) {
        self.gestures.entry(owner).or_default().push(input);
        self.bump_declaration_context();
    }
}

impl UiContext<'_> {
    /// Drain gestures once inside a layout that opted in with `gesture_input`.
    pub fn take_gestures(&mut self) -> Vec<GestureInput> {
        self.engine
            .gestures
            .remove(&self.parent)
            .unwrap_or_default()
    }
}
