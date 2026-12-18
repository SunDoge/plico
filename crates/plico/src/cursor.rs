#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
/// Platform cursor requested by the hovered retained node.
pub enum CursorStyle {
    /// Platform default arrow.
    #[default]
    Default,
    /// Link or button pointer.
    Pointer,
    /// Editable text caret.
    Text,
    /// Precise crosshair.
    Crosshair,
    /// Movable content.
    Move,
    /// Busy cursor.
    Wait,
    /// Operation is unavailable.
    NotAllowed,
    /// Horizontal resize.
    EwResize,
    /// Vertical resize.
    NsResize,
    /// Draggable content at rest.
    Grab,
    /// A drag has crossed the movement threshold.
    Grabbing,
    /// Hide the pointer while it is over this node, e.g. during video playback.
    Hidden,
}

/// Requested behavior while the window has pointer and keyboard focus.
/// Unsupported hosts keep the pointer free.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PointerConstraint {
    /// Normal desktop pointer.
    #[default]
    Free,
    /// Keep the pointer inside the content surface.
    Confined,
    /// Hide the pointer and report relative motion once the compositor locks it.
    Locked,
}

/// Relative movement from a locked pointer, in compositor units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeMotion {
    /// Motion after applying desktop acceleration.
    pub delta: (f64, f64),
    /// Motion without desktop acceleration.
    pub unaccelerated: (f64, f64),
    /// Monotonic device timestamp with an unspecified origin.
    pub timestamp_us: u64,
}
