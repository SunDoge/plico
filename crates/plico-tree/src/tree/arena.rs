//! The arena owns slot identity and recycles layout storage on unmount.
use super::{Key, NodeId, RootWidget, TreeInner, TypeId, Widget, WidgetPod};
use crate::{DirtyFlags, Point, Size};
use kurbo::Rect;

pub(super) struct PodArena {
    slots: Vec<Option<WidgetPod>>,
    // Local keys are needed for checkpoints even before a parent's pending children are published.
    checkpoint_local_keys: Vec<Key>,
    free: Vec<usize>,
    layout_pool: crate::shared_layout::LayoutPool,
    root: NodeId,
}

impl Default for PodArena {
    fn default() -> Self {
        let root = NodeId::allocate(0);
        Self {
            slots: vec![Some(Self::new_pod(
                root,
                None,
                0,
                TypeId::of::<RootWidget>(),
                Box::new(RootWidget),
            ))],
            checkpoint_local_keys: vec![Key::pos(0)],
            free: Vec::new(),
            layout_pool: Default::default(),
            root,
        }
    }
}

impl PodArena {
    pub(super) fn iter(&self) -> impl Iterator<Item = &WidgetPod> {
        self.slots.iter().flatten()
    }

    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut WidgetPod> {
        self.slots.iter_mut().flatten()
    }

    pub(super) fn get_mut(&mut self, id: NodeId) -> Option<&mut WidgetPod> {
        self.slots
            .get_mut(id.slot())?
            .as_mut()
            .filter(|pod| pod.id == id)
    }

    pub(super) fn remove(&mut self, id: NodeId) -> Option<WidgetPod> {
        let slot = self.slots.get_mut(id.slot())?;
        let mut pod = slot.take_if(|pod| pod.id == id)?;
        self.free.push(id.slot());
        self.layout_pool.release(std::mem::take(&mut pod.taffy));
        Some(pod)
    }

    fn new_pod(
        id: NodeId,
        parent: Option<NodeId>,
        scope: u64,
        widget_type: TypeId,
        widget: Box<dyn Widget>,
    ) -> WidgetPod {
        let presentation = widget.presentation();
        WidgetPod {
            id,
            scope,
            parent,
            widget_type,
            presentation,
            text_rest: presentation.translation(),
            widget: Some(widget),
            children: Vec::new(),
            duplicate_children: false,
            hit_axis: Default::default(),
            origin: Point::ZERO,
            layout_rest: Point::ZERO,
            layout_motion: None,
            size: Size::ZERO,
            layout_hidden: false,
            layout_uses_device_scale: Default::default(),
            style_motion_active: false,
            world_rect: Rect::ZERO,
            world_scale: 1.,
            dirty: DirtyFlags::ALL,
            last_constraints: None,
            taffy: Default::default(),
            cached_scene: None,
            last_paint_state: (false, false, false, false),
        }
    }
}

impl TreeInner {
    pub(crate) fn root(&self) -> NodeId {
        self.arena.root
    }

    pub(crate) fn alloc_pod(
        &mut self,
        parent: Option<NodeId>,
        identity: crate::key::ChildIdentity,
        widget_type: TypeId,
        widget: Box<dyn Widget>,
    ) -> NodeId {
        self.created += 1;
        let slot = self.arena.free.pop().unwrap_or(self.arena.slots.len());
        let id = NodeId::allocate(slot);
        let mut pod = PodArena::new_pod(id, parent, identity.scope, widget_type, widget);
        pod.taffy = self.arena.layout_pool.acquire();
        if slot == self.arena.slots.len() {
            self.arena.slots.push(Some(pod));
            self.arena.checkpoint_local_keys.push(identity.key);
        } else {
            self.arena.slots[slot] = Some(pod);
            self.arena.checkpoint_local_keys[slot] = identity.key;
        }
        id
    }

    pub(crate) fn checkpoint_key(&self, id: NodeId, scope: u64) -> Key {
        crate::key::ChildIdentity {
            key: self.arena.checkpoint_local_keys[id.slot()],
            scope,
        }
        .encoded_key()
    }

    #[inline]
    pub(crate) fn get_pod(&self, id: NodeId) -> Option<&WidgetPod> {
        self.arena
            .slots
            .get(id.slot())?
            .as_ref()
            .filter(|pod| pod.id == id)
    }

    #[inline]
    pub(crate) fn pod(&self, id: NodeId) -> &WidgetPod {
        self.get_pod(id).expect("stale or foreign layout handle")
    }

    #[inline]
    pub(crate) fn pod_mut(&mut self, id: NodeId) -> &mut WidgetPod {
        self.arena
            .get_mut(id)
            .expect("stale or foreign layout handle")
    }

    pub(crate) fn node_count(&self) -> usize {
        self.arena.slots.len() - self.arena.free.len()
    }
}
