use std::sync::Arc;

use kurbo::{Point, Rect};
use plico::{
    DragImage, DropAction, NativeDragOptions, NativeDragOutcome, NativeDragPreview,
    NativeDragRequest, transfer::Data,
};
use plico_renderer::{PointerButton, PointerEvent, PointerId, PointerPhase, PointerType, UiEvent};

use crate::{NodeId, tree::TreeInner, widgets::drag::DragAreaWidget};

const DRAG_DISTANCE: f64 = 4.;

pub(crate) struct DragTransfer {
    data: Data,
    actions: Arc<[DropAction]>,
    image: Option<DragImage>,
}

impl DragTransfer {
    pub(crate) fn new(data: Data, options: NativeDragOptions<'_>) -> Self {
        Self {
            data,
            actions: if options.actions.is_empty() {
                Arc::from([DropAction::Copy])
            } else {
                options.actions.into()
            },
            image: options.preview.cloned(),
        }
    }
}

#[derive(Clone, Copy)]
struct Press {
    target: NodeId,
    source: NodeId,
    pointer: PointerId,
    position: Point,
    touch: bool,
}

struct Transfer {
    node: NodeId,
    id: u64,
    actions: Arc<[DropAction]>,
}

#[derive(Default)]
pub(crate) struct NativeDrags {
    press: Option<Press>,
    active: Option<Transfer>,
    outcome: Option<(NodeId, NativeDragOutcome)>,
    next_id: u64,
}

impl NativeDrags {
    pub(crate) fn dragging(&self, node: NodeId) -> bool {
        self.active
            .as_ref()
            .is_some_and(|transfer| transfer.node == node)
    }

    pub(crate) fn take_outcome(&mut self, node: NodeId) -> Option<NativeDragOutcome> {
        if self
            .outcome
            .as_ref()
            .is_some_and(|(owner, _)| *owner == node)
        {
            return self.outcome.take().map(|(_, outcome)| outcome);
        }
        None
    }

    pub(crate) fn remove(&mut self, node: NodeId) {
        if self
            .press
            .is_some_and(|press| press.source == node || press.target == node)
        {
            self.press = None;
        }
        if self
            .outcome
            .as_ref()
            .is_some_and(|(owner, _)| *owner == node)
        {
            self.outcome = None;
        }
    }
}

impl TreeInner {
    pub(crate) fn release_native_drag_press(&mut self, event: &UiEvent) {
        match event {
            UiEvent::Pointer(ev) if matches!(ev.phase, PointerPhase::Up | PointerPhase::Cancel) => {
                if self
                    .native_drags
                    .press
                    .is_some_and(|press| press.pointer == ev.properties.id)
                    && (ev.phase == PointerPhase::Cancel
                        || ev.button == Some(PointerButton::Primary)
                        || ev.properties.pointer_type == PointerType::Touch)
                {
                    self.native_drags.press = None;
                }
            }
            UiEvent::Focus(false) => self.native_drags.press = None,
            _ => {}
        }
    }

    pub(crate) fn arm_native_drag(&mut self, event: &PointerEvent) {
        let touch = event.properties.pointer_type == PointerType::Touch;
        let primary = event.button == Some(PointerButton::Primary) || touch;
        if cfg!(target_arch = "wasm32")
            || !primary
            || !event.properties.primary
            || self.native_drags.active.is_some()
        {
            return;
        }
        self.native_drags.press = None;
        let Some(target) = self.pressed else {
            return;
        };
        let source = std::iter::successors(Some(target), |&id| self.get_pod(id)?.parent)
            .find(|&id| self.drag_transfer(id).is_some());
        self.native_drags.press = source.map(|source| Press {
            target,
            source,
            pointer: event.properties.id,
            position: Point::new(event.position.x, event.position.y),
            touch,
        });
    }

    pub(crate) fn start_native_drag(&mut self, event: &PointerEvent) -> Option<NativeDragRequest> {
        let press = self.native_drags.press?;
        if event.phase != PointerPhase::Move || press.pointer != event.properties.id {
            return None;
        }
        if self.pressed != Some(press.target) || self.is_inert(press.source) {
            self.native_drags.press = None;
            return None;
        }
        let position = Point::new(event.position.x, event.position.y);
        let distance = position.distance_squared(press.position);
        if !distance.is_finite() || distance < DRAG_DISTANCE * DRAG_DISTANCE {
            return None;
        }
        self.native_drags.press = None;
        let source = self.drag_transfer(press.source)?;
        if source
            .data
            .items()
            .iter()
            .all(|item| item.formats().next().is_none())
        {
            return None;
        }
        let image = source.image.clone();
        let preview = self.drag_preview(press.source, press.position);
        let id = self.native_drags.next_id;
        let request = NativeDragRequest {
            touch: press.touch,
            id,
            data: source.data.snapshot(),
            actions: source.actions.clone(),
            preview,
            image,
        };
        self.native_drags.next_id = id.wrapping_add(1);
        self.native_drags.active = Some(Transfer {
            node: press.source,
            id,
            actions: request.actions.clone(),
        });
        Some(request)
    }

    pub(crate) fn finish_native_drag(&mut self, id: u64, outcome: NativeDragOutcome) -> bool {
        if self
            .native_drags
            .active
            .as_ref()
            .is_none_or(|drag| drag.id != id)
        {
            return false;
        }
        let transfer = self
            .native_drags
            .active
            .take()
            .expect("matching system drag");
        if self.drag_transfer(transfer.node).is_none() {
            return false;
        }
        let outcome = match outcome {
            NativeDragOutcome::Dropped(Some(action)) if !transfer.actions.contains(&action) => {
                NativeDragOutcome::Failed(format!(
                    "Destination returned disallowed drag operation {action:?}"
                ))
            }
            outcome => outcome,
        };
        self.native_drags.outcome = Some((transfer.node, outcome));
        true
    }

    fn drag_transfer(&self, id: NodeId) -> Option<&DragTransfer> {
        self.get_pod(id)?
            .widget
            .as_deref()?
            .as_any()
            .downcast_ref::<DragAreaWidget>()?
            .native_transfer()
    }

    fn drag_preview(&self, id: NodeId, grab: Point) -> Option<NativeDragPreview> {
        let mut bounds = self.rect_of(id)?.intersect(Rect::new(
            0.,
            0.,
            f64::from(self.viewport.width),
            f64::from(self.viewport.height),
        ));
        let mut parent = self.get_pod(id)?.parent;
        while let Some(id) = parent {
            let pod = self.get_pod(id)?;
            if pod
                .widget
                .as_deref()
                .is_some_and(|widget| widget.clips_children())
            {
                bounds = bounds.intersect(pod.world_rect);
            }
            parent = pod.parent;
        }
        let bounds = [bounds.x0, bounds.y0, bounds.x1, bounds.y1].map(|edge| edge.round() as i32);
        (bounds[2] > bounds[0] && bounds[3] > bounds[1]).then(|| NativeDragPreview {
            bounds,
            grab: [grab.x.round() as i32, grab.y.round() as i32],
        })
    }
}
