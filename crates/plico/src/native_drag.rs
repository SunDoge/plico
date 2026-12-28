//! Portable control-level sources and destinations for system drag and drop.
mod transfer;
use std::sync::Arc;

/// Portable representations of a native drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropFormat {
    Text,
    UriList,
    Html,
    Png,
}

/// Operation negotiated by the system drag session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropAction {
    Copy,
    Move,
    Link,
}

/// Metadata advertised by the source. Reading it does not fetch any data.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeDragOffer {
    pub id: i64,
    pub position: Option<[f64; 2]>,
    pub formats: Vec<DropFormat>,
    pub proposed_action: Option<DropAction>,
}

impl NativeDragOffer {
    /// A copy offer, with an optional position in logical window coordinates.
    pub fn copy(
        id: i64,
        position: impl Into<Option<[f64; 2]>>,
        formats: impl Into<Vec<DropFormat>>,
    ) -> Self {
        Self {
            id,
            position: position.into(),
            formats: formats.into(),
            proposed_action: Some(DropAction::Copy),
        }
    }
}

/// Negotiated formats and operations, both in recipient preference order.
#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DropAcceptance {
    pub formats: Vec<DropFormat>,
    pub actions: Vec<DropAction>,
}

/// Materialized representations received on a drop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropData {
    Text(Arc<str>),
    Uris(Arc<[String]>),
    Html(Arc<str>),
    /// Encoded PNG file bytes.
    Png(Arc<[u8]>),
}

/// One completed system drop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeDrop {
    pub data: Vec<DropData>,
    /// The selected action, when the platform reports it.
    pub action: Option<DropAction>,
}

impl NativeDrop {
    pub fn copy(data: impl Into<Vec<DropData>>) -> Self {
        Self {
            data: data.into(),
            action: Some(DropAction::Copy),
        }
    }
}

/// Native data transfer transport for desktop hosts.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum NativeDragEvent {
    Hover(NativeDragOffer),
    Leave(i64),
    RequestDrop(NativeDragOffer),
    /// Return a handled event response only if the destination accepted the payload.
    /// A missing payload releases the reservation after a failed or canceled read.
    Drop {
        id: i64,
        drop: Option<NativeDrop>,
    },
    Finished {
        id: u64,
        outcome: NativeDragOutcome,
    },
}

/// Result of one drag started by this control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeDragOutcome {
    Dropped(Option<DropAction>),
    Canceled,
    Failed(String),
}

/// Current outgoing drag status and a newly completed result.
#[derive(Debug, Default)]
pub struct NativeDragResponse {
    pub dragging: bool,
    pub outcome: Option<NativeDragOutcome>,
}

/// Optional preview for a system drag. Each image pixel occupies one logical pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DragImage {
    pub image: crate::ImageAsset,
    /// Position of the pointer relative to the top-left corner in image pixels.
    pub hotspot: [i32; 2],
}

/// System drag operations and the image shown under the pointer.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeDragOptions<'a> {
    pub actions: &'a [DropAction],
    /// Defaults to a snapshot of the control when available.
    pub preview: Option<&'a DragImage>,
}

/// Crop and hot spot in logical window pixels for the native drag preview.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeDragPreview {
    pub bounds: [i32; 4],
    pub grab: [i32; 2],
}

/// Request emitted when a primary drag crosses its threshold.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeDragRequest {
    /// The initiating press came from a touch contact.
    pub touch: bool,
    pub id: u64,
    pub data: crate::transfer::Data,
    pub actions: Arc<[DropAction]>,
    pub preview: Option<NativeDragPreview>,
    pub image: Option<DragImage>,
}
