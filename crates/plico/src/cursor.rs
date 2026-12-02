#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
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
}
