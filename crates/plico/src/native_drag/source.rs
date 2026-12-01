use super::*;

pub(super) struct ActiveDrag {
    entity: Entity,
    id: u64,
    actions: Arc<[DropAction]>,
}

enum SourceData {
    Ready(Arc<[DropData]>),
    Transfer(crate::transfer::Data),
    Deferred(Box<dyn Fn() -> Vec<DropData> + Send + Sync>),
}

pub(crate) struct NativeDragSource {
    data: SourceData,
    image: Option<DragImage>,
    actions: Arc<[DropAction]>,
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

    /// Offer ordered transfer items. Each drag receives its own lazy provider cache.
    pub fn native_drag_transfer(
        &mut self,
        data: &crate::transfer::Data,
        options: NativeDragOptions<'_>,
    ) -> NativeDragResponse {
        self.native_drag_source(SourceData::Transfer(data.clone()), options)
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
        let dragging = native
            .active
            .as_ref()
            .is_some_and(|drag| drag.entity == self.parent);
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
            SourceData::Ready(data) => DropData::outgoing_data(data),
            SourceData::Transfer(data) => data.snapshot(),
            SourceData::Deferred(data) => DropData::outgoing_data(&data()),
        };
        if data
            .items()
            .iter()
            .all(|item| item.formats().next().is_none())
        {
            return None;
        }
        let id = self.native_drag.next_request;
        self.native_drag.next_request = id.wrapping_add(1);
        self.native_drag.active = Some(ActiveDrag {
            entity,
            id,
            actions: source.actions.clone(),
        });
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
        let Some(active) = &self.native_drag.active else {
            return false;
        };
        if id != active.id {
            return false;
        }
        let entity = active.entity;
        let outcome = match outcome {
            NativeDragOutcome::Dropped(Some(action)) if !active.actions.contains(&action) => {
                NativeDragOutcome::Failed(format!(
                    "Destination returned disallowed drag operation {action:?}"
                ))
            }
            outcome => outcome,
        };
        self.native_drag.active = None;
        self.native_drag.outcome = Some((entity, outcome));
        self.bump_declaration_context();
        true
    }
}
