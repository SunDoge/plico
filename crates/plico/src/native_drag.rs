//! Portable control-level sources and destinations for system drag and drop.
use crate::{Engine, Entity, UiContext};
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
    pub data: Arc<[DropData]>,
    pub actions: Arc<[DropAction]>,
    pub preview: Option<NativeDragPreview>,
    pub image: Option<DragImage>,
}

enum SourceData {
    Ready(Arc<[DropData]>),
    Deferred(Box<dyn Fn() -> Vec<DropData> + Send + Sync>),
}

pub(crate) struct NativeDragSource {
    data: SourceData,
    image: Option<DragImage>,
    actions: Arc<[DropAction]>,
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
    active: Option<(Entity, u64)>,
    next_request: u64,
    pub(crate) outcome: Option<(Entity, NativeDragOutcome)>,
    pub(crate) targets: HashMap<Entity, DropAcceptance>,
    pub(crate) over: Option<(Entity, NativeDragOffer)>,
    pending: HashMap<i64, Entity>,
    pub(crate) dropped: Option<(Entity, NativeDrop)>,
}

impl UiContext<'_> {
    /// Start a native drag when a held primary pointer moves four logical pixels.
    /// An empty action list uses Copy. An empty data list preserves the click.
    pub fn native_drag(&mut self, data: &[DropData], actions: &[DropAction]) -> NativeDragResponse {
        self.native_drag_with(
            data,
            NativeDragOptions {
                actions,
                ..Default::default()
            },
        )
    }

    /// Register a system drag with an optional application-supplied image.
    pub fn native_drag_with(
        &mut self,
        data: &[DropData],
        options: NativeDragOptions<'_>,
    ) -> NativeDragResponse {
        self.native_drag_source(SourceData::Ready(data.into()), options)
    }

    /// Build the data snapshot only when the drag starts. The native host encodes
    /// individual representations on demand as the destination requests them.
    pub fn native_drag_from(
        &mut self,
        data: impl Fn() -> Vec<DropData> + Send + Sync + 'static,
        actions: &[DropAction],
    ) -> NativeDragResponse {
        self.native_drag_from_with(
            data,
            NativeDragOptions {
                actions,
                ..Default::default()
            },
        )
    }

    /// Build the payload on the first drag movement and use the declared preview.
    pub fn native_drag_from_with(
        &mut self,
        data: impl Fn() -> Vec<DropData> + Send + Sync + 'static,
        options: NativeDragOptions<'_>,
    ) -> NativeDragResponse {
        self.native_drag_source(SourceData::Deferred(Box::new(data)), options)
    }

    fn native_drag_source(
        &mut self,
        data: SourceData,
        options: NativeDragOptions<'_>,
    ) -> NativeDragResponse {
        let native = &mut self.engine.native_drag;
        native.sources.insert(
            self.parent,
            NativeDragSource {
                data,
                image: options.preview.cloned(),
                actions: if options.actions.is_empty() {
                    [DropAction::Copy].into()
                } else {
                    options.actions.into()
                },
            },
        );
        let dragging = native.active.is_some_and(|(owner, _)| owner == self.parent);
        let outcome = if native
            .outcome
            .as_ref()
            .is_some_and(|(owner, _)| *owner == self.parent)
        {
            native.outcome.take().map(|(_, outcome)| outcome)
        } else {
            None
        };
        NativeDragResponse { dragging, outcome }
    }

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
    pub fn has_native_drag_sources(&self) -> bool {
        !self.native_drag.sources.is_empty()
    }

    #[doc(hidden)]
    pub fn is_native_drag_source(&self, entity: Entity) -> bool {
        self.native_drag.sources.contains_key(&entity)
    }

    #[doc(hidden)]
    pub fn begin_native_drag(&mut self, entity: Entity) -> Option<NativeDragRequest> {
        if self.native_drag.active.is_some() {
            return None;
        }
        let source = self.native_drag.sources.get(&entity)?;
        let data = match &source.data {
            SourceData::Ready(data) => data.clone(),
            SourceData::Deferred(data) => data().into(),
        };
        if data.is_empty() {
            return None;
        }
        let id = self.native_drag.next_request;
        self.native_drag.next_request = id.wrapping_add(1);
        self.native_drag.active = Some((entity, id));
        let actions = source.actions.clone();
        let image = source.image.clone();
        self.bump_declaration_context();
        Some(NativeDragRequest {
            touch: false,
            image,
            id,
            data,
            actions,
            preview: None,
        })
    }

    #[doc(hidden)]
    pub fn finish_native_drag(&mut self, id: u64, outcome: NativeDragOutcome) -> bool {
        let Some((entity, active_id)) = self.native_drag.active else {
            return false;
        };
        if id != active_id {
            return false;
        }
        self.native_drag.active = None;
        self.native_drag.outcome = Some((entity, outcome));
        self.bump_declaration_context();
        true
    }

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
