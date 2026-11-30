//! Same-window value drag and drop, following MyGO ui/dragdrop.go.
use crate::{Entity, UiContext};
use std::{any::Any, collections::HashMap, sync::Arc};

#[doc(hidden)]
pub type DragValue = Arc<dyn Any + Send + Sync>;

type Accept = Box<dyn Fn(&DragValue) -> bool + Send + Sync>;

#[derive(Default)]
pub(crate) struct DragDrop {
    pub(crate) sources: HashMap<Entity, DragValue>,
    pub(crate) targets: HashMap<Entity, Vec<Accept>>,
    pub(crate) value: Option<(Entity, DragValue)>,
    pub(crate) over: Option<Entity>,
    pub(crate) dropped: Option<(Entity, DragValue)>,
    pub(crate) missed: Option<(Entity, [f64; 2])>,
}

/// Value currently over a drop target and the value released on it this pass.
pub struct DropResponse<T> {
    pub over: Option<Arc<T>>,
    pub dropped: Option<Arc<T>>,
}

/// Status of a control registered with [`UiContext::drag`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragResponse {
    pub dragging: bool,
    /// The release point in window coordinates when no target accepted the drop.
    pub missed: Option<[f64; 2]>,
}

impl UiContext<'_> {
    /// Use this element as a same-window drag source. Held movement of at
    /// least four logical pixels starts dragging and consumes the click.
    /// A nested source takes precedence over its ancestors.
    pub fn drag(&mut self, value: impl Any + Send + Sync) -> DragResponse {
        let drag = &mut self.engine.drag_drop;
        let value = Arc::new(value) as DragValue;
        drag.sources.insert(self.parent, value.clone());
        let dragging = if let Some((_, current)) = drag
            .value
            .as_mut()
            .filter(|(source, _)| *source == self.parent)
        {
            *current = value;
            true
        } else {
            false
        };
        let missed = match drag.missed {
            Some((source, point)) if source == self.parent => {
                drag.missed = None;
                Some(point)
            }
            _ => None,
        };
        if dragging {
            // A destination declared later in the frame can read the refreshed
            // value even if it was memoized before the source changed.
            self.engine.bump_declaration_context();
        }
        DragResponse { dragging, missed }
    }

    /// Accept values of type `T` on this element, including its descendants.
    /// A nested target that accepts the value takes precedence.
    pub fn drop_target<T: Send + Sync + 'static>(&mut self) -> DropResponse<T> {
        self.drop_target_if(|_: &T| true)
    }

    /// Accept only the values for which the predicate returns true.
    pub fn drop_target_if<T: Send + Sync + 'static>(
        &mut self,
        accepts: impl Fn(&T) -> bool + Send + Sync + 'static,
    ) -> DropResponse<T> {
        let drag = &mut self.engine.drag_drop;
        let accepted = |value: &DragValue| value.downcast_ref::<T>().is_some_and(&accepts);
        let read = |value: &DragValue| {
            accepted(value)
                .then(|| value.clone().downcast::<T>().ok())
                .flatten()
        };
        let over = drag
            .over
            .filter(|&target| target == self.parent)
            .and_then(|_| read(&drag.value.as_ref()?.1));
        let dropped = drag.dropped.as_ref().and_then(|(target, value)| {
            if *target == self.parent {
                read(value)
            } else {
                None
            }
        });
        if dropped.is_some() {
            drag.dropped = None;
        }
        drag.targets
            .entry(self.parent)
            .or_default()
            .push(Box::new(move |value| {
                value.downcast_ref::<T>().is_some_and(&accepts)
            }));
        DropResponse { over, dropped }
    }
}

impl crate::Engine {
    pub(crate) fn begin_value_drag(&mut self, source: Entity, value: DragValue) {
        self.bump_declaration_context();
        self.drag_drop.value = Some((source, value));
    }

    #[doc(hidden)]
    pub fn has_value_drag_sources(&self) -> bool {
        !self.drag_drop.sources.is_empty()
    }

    #[doc(hidden)]
    pub fn is_value_drag_source(&self, entity: Entity) -> bool {
        self.drag_drop.sources.contains_key(&entity)
    }

    #[doc(hidden)]
    pub fn begin_element_drag(&mut self, entity: Entity) -> bool {
        let Some(value) = self.drag_drop.sources.get(&entity).cloned() else {
            return false;
        };
        self.begin_value_drag(entity, value);
        true
    }

    #[doc(hidden)]
    pub fn has_drag_value(&self, owner: Entity) -> bool {
        self.drag_drop
            .value
            .as_ref()
            .is_some_and(|(source, _)| *source == owner)
    }

    #[doc(hidden)]
    pub fn accepts_drag_value(&self, entity: Entity) -> bool {
        self.drag_drop.targets.get(&entity).is_some_and(|targets| {
            self.drag_drop
                .value
                .as_ref()
                .is_some_and(|(_, value)| targets.iter().any(|accepts| accepts(value)))
        })
    }

    #[doc(hidden)]
    pub fn set_drag_over(&mut self, target: Option<Entity>) -> bool {
        let changed = self.drag_drop.over != target;
        if changed {
            self.drag_drop.over = target;
            self.bump_declaration_context();
        }
        changed
    }

    #[doc(hidden)]
    pub fn end_value_drag(&mut self, target: Option<Entity>, missed: Option<[f64; 2]>) {
        if let Some((source, value)) = self.drag_drop.value.take() {
            self.bump_declaration_context();
            self.set_collection_drag_count(source, None);
            self.drag_drop.missed = missed
                .filter(|_| target.is_none())
                .map(|point| (source, point));
            self.drag_drop.dropped = target.map(|target| (target, value));
        }
        self.drag_drop.over = None;
    }
}
