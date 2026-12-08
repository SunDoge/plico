//! Localized gesture input delivered to a layout in event order.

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
