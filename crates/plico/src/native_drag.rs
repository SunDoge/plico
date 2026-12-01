//! Portable control-level sources and destinations for system drag and drop.
mod source;
mod transfer;
use crate::{Engine, Entity, UiContext};
use source::{ActiveDrag, NativeDragSource};
use std::{collections::HashMap, sync::Arc};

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

/// Native data transfer transport for desktop hosts.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum NativeDragEvent {
    Hover(NativeDragOffer),
    Leave(i64),
    RequestDrop(NativeDragOffer),
    Drop { id: i64, drop: Option<NativeDrop> },
    Finished { id: u64, outcome: NativeDragOutcome },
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

/// Current offer and a completed drop, if any, for this declaration.
#[derive(Default)]
pub struct NativeDropResponse {
    pub over: Option<NativeDragOffer>,
    pub dropped: Option<NativeDrop>,
}

#[derive(Default)]
pub(crate) struct NativeDrag {
    pub(crate) sources: HashMap<Entity, NativeDragSource>,
    active: Option<ActiveDrag>,
    next_request: u64,
    pub(crate) outcome: Option<(Entity, NativeDragOutcome)>,
    pub(crate) targets: HashMap<Entity, DropAcceptance>,
    pub(crate) over: Option<(Entity, NativeDragOffer)>,
    pending: HashMap<i64, Entity>,
    pub(crate) dropped: Option<(Entity, NativeDrop)>,
}

impl UiContext<'_> {
    /// Accept a system drop on this element. The innermost matching destination
    /// takes priority. Empty formats decline the offer; empty actions default to copy.
    pub fn native_drop(
        &mut self,
        formats: &[DropFormat],
        actions: &[DropAction],
    ) -> NativeDropResponse {
        let native = &mut self.engine.native_drag;
        native.targets.insert(
            self.parent,
            DropAcceptance {
                formats: formats.to_vec(),
                actions: if actions.is_empty() {
                    vec![DropAction::Copy]
                } else {
                    actions.to_vec()
                },
            },
        );
        let over = native
            .over
            .as_ref()
            .and_then(|(id, offer)| (*id == self.parent).then(|| offer.clone()));
        let dropped = if native
            .dropped
            .as_ref()
            .is_some_and(|(id, _)| *id == self.parent)
        {
            native.dropped.take().map(|(_, drop)| drop)
        } else {
            None
        };
        NativeDropResponse { over, dropped }
    }
}

impl Engine {
    #[doc(hidden)]
    pub fn has_native_drop_targets(&self) -> bool {
        !self.native_drag.targets.is_empty()
    }

    #[doc(hidden)]
    pub fn native_drop_formats(
        &self,
        entity: Entity,
        offer: &NativeDragOffer,
    ) -> Option<DropAcceptance> {
        let target = self.native_drag.targets.get(&entity)?;
        if target.actions.is_empty() {
            return None;
        }
        let mut formats = Vec::new();
        for format in target.formats.iter().copied() {
            if offer.formats.contains(&format) && !formats.contains(&format) {
                formats.push(format);
            }
        }
        (!formats.is_empty()).then(|| DropAcceptance {
            formats,
            actions: target.actions.clone(),
        })
    }

    #[doc(hidden)]
    pub fn set_native_drag_over(&mut self, over: Option<(Entity, NativeDragOffer)>) -> bool {
        if self.native_drag.over == over {
            return false;
        }
        self.native_drag.over = over;
        self.bump_declaration_context();
        true
    }

    #[doc(hidden)]
    pub fn reserve_native_drop(&mut self, id: i64, target: Entity) {
        self.native_drag.pending.insert(id, target);
    }

    #[doc(hidden)]
    pub fn complete_native_drop(&mut self, id: i64, drop: Option<NativeDrop>) -> bool {
        let Some(target) = self.native_drag.pending.remove(&id) else {
            return false;
        };
        if let Some(drop) = drop
            && self
                .nodes
                .get(target)
                .is_some_and(|node| !node.style.disabled)
            && self.native_drag.targets.contains_key(&target)
        {
            self.native_drag.dropped = Some((target, drop));
            self.bump_declaration_context();
            return true;
        }
        false
    }
}
