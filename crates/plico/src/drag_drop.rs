//! Same-window value drag and drop, following MyGO ui/dragdrop.go.
use std::{any::Any, sync::Arc};

#[doc(hidden)]
pub type DragValue = Arc<dyn Any + Send + Sync>;

/// Value currently over a drop target and the value released on it this pass.
pub struct DropResponse<T> {
    pub over: Option<Arc<T>>,
    pub dropped: Option<Arc<T>>,
}

/// Status of a registered drag source.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragResponse {
    pub dragging: bool,
    /// The release point in window coordinates when no target accepted the drop.
    pub missed: Option<[f64; 2]>,
}
