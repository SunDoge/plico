//! Host services for renderer widgets mounted in the retained tree.

use kurbo::Affine;
use plico_renderer::{
    MultiClickSettings, TextContext, WakeCallback, WidgetChanges, WidgetGeometry,
    source::GpuContext,
};
use web_time::Instant;

use crate::{DirtyFlags, NodeId, tree::TreeInner};

use super::{TreeSource, TreeView};

#[derive(Default)]
pub(crate) struct HostedServices {
    pub(super) gpu: Option<GpuContext>,
    pub(super) wake: Option<WakeCallback>,
    pub(super) clicks: MultiClickSettings,
    pub(crate) nodes: Vec<NodeId>,
}

impl TreeInner {
    fn hosted_animation_deadline(&self, id: NodeId) -> Option<Instant> {
        self.get_pod(id)?
            .widget
            .as_deref()?
            .hosted_animation_deadline()
    }

    pub(crate) fn register_hosted(&mut self, id: NodeId) {
        if !self.hosted.nodes.contains(&id) {
            self.hosted.nodes.push(id);
        }
    }

    pub(crate) fn install_host_services_for(&mut self, id: NodeId) {
        let gpu = self.hosted.gpu.clone();
        let wake = self.hosted.wake.clone();
        let clicks = self.hosted.clicks;
        if let Some(widget) = self.pod_mut(id).widget.as_deref_mut() {
            widget.install_host_services(gpu, wake, clicks);
        }
    }

    pub(super) fn install_host_services(&mut self) {
        for index in 0..self.hosted.nodes.len() {
            self.install_host_services_for(self.hosted.nodes[index]);
        }
    }
}

impl<V: TreeView> TreeSource<V> {
    pub(super) fn sync_hosted_geometry(&mut self, text: &mut TextContext) {
        let time = self.tree.time();
        for index in 0..self.tree.inner.hosted.nodes.len() {
            let tree = &mut self.tree.inner;
            let id = tree.hosted.nodes[index];
            let device_scale = tree.device_scale;
            let pod = tree.pod_mut(id);
            if pod.world_scale == 0. {
                continue;
            }
            let placement = Affine::translate(pod.world_rect.origin().to_vec2())
                * Affine::scale(pod.world_scale);
            let geometry = WidgetGeometry {
                content_size: [pod.size.width, pod.size.height],
                device_scale,
                local_to_window: placement.as_coeffs(),
                window_to_local: placement.inverse().as_coeffs(),
            };
            if let Some(mut widget) = pod.widget.take() {
                widget.sync_hosted_geometry(geometry, time);
                let changes = widget.hosted_layout_feedback(text, &|node| tree.rect_of(node));
                tree.pod_mut(id).widget = Some(widget);
                if changes.contains(WidgetChanges::LAYOUT) {
                    // Layout feedback may ask the enclosing view to reveal content.
                    self.tree.needs_rebuild = true;
                }
                self.apply_hosted_changes(id, changes);
            }
        }
    }

    pub(super) fn hosted_animation_deadline(&self) -> Option<Instant> {
        let tree = &self.tree.inner;
        tree.hosted
            .nodes
            .iter()
            .filter_map(|&id| tree.hosted_animation_deadline(id))
            .min()
    }

    pub(super) fn invalidate_due_hosted_frames(&mut self) {
        let tree = &mut self.tree.inner;
        if tree.hosted.nodes.is_empty() {
            return;
        }
        let now = Instant::now();
        for index in 0..tree.hosted.nodes.len() {
            let id = tree.hosted.nodes[index];
            if tree
                .get_pod(id)
                .and_then(|pod| pod.widget.as_deref())
                .is_some_and(|widget| widget.take_due_hosted_frame(now))
            {
                tree.mark_dirty(id, DirtyFlags::PAINT);
                self.tree.needs_paint = true;
            }
        }
    }

    pub(super) fn poll_hosted(&mut self) -> bool {
        let mut changed = false;
        for index in 0..self.tree.inner.hosted.nodes.len() {
            let id = self.tree.inner.hosted.nodes[index];
            changed |= self.poll_hosted_node(id);
        }
        changed
    }

    pub(super) fn poll_hosted_node(&mut self, id: NodeId) -> bool {
        let tree = &mut self.tree.inner;
        let Some(widget) = tree.pod_mut(id).widget.as_deref_mut() else {
            return false;
        };
        let changes = widget.poll_hosted();
        self.apply_hosted_changes(id, changes)
    }

    fn apply_hosted_changes(&mut self, id: NodeId, changes: WidgetChanges) -> bool {
        if changes.is_empty() {
            return false;
        }
        self.tree.needs_rebuild |= changes
            .intersects(WidgetChanges::HOST_VIEW | WidgetChanges::VALUE | WidgetChanges::SELECTION);
        let mut dirty = DirtyFlags::PAINT;
        if changes.contains(WidgetChanges::LAYOUT) {
            dirty |= DirtyFlags::LAYOUT;
        }
        if changes.contains(WidgetChanges::SEMANTICS) {
            dirty |= DirtyFlags::ACCESS;
        }
        self.tree.inner.mark_dirty(id, dirty);
        self.tree.needs_paint = true;
        self.last_semantics = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TreeTester, prelude::*};
    use plico_renderer::{FrameSource, PaintContext, Widget};
    use std::{cell::RefCell, rc::Rc, time::Duration};

    #[derive(Default)]
    struct Probe {
        paints: usize,
        deadlines: [Option<Instant>; 2],
    }

    impl Widget for Probe {
        fn paint(&mut self, _: &mut PaintContext<'_>) {
            self.paints += 1;
        }

        fn animation_deadline(&self) -> Option<Instant> {
            self.deadlines.get(self.paints - 1).copied().flatten()
        }
    }

    struct View {
        animated: Rc<RefCell<Probe>>,
        static_surface: Rc<RefCell<Probe>>,
        declarations: usize,
    }

    impl TreeView for View {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.declarations += 1;
            row().show(ui, |ui| {
                hosted(&self.animated).width(50.).height(50.).show(ui);
                hosted(&self.static_surface).width(50.).height(50.).show(ui);
            });
        }
    }

    #[test]
    fn hosted_timers_repaint_only_the_due_surface() {
        let due = Instant::now();
        let later = due + Duration::from_secs(60);
        let animated = Rc::new(RefCell::new(Probe {
            paints: 0,
            deadlines: [Some(due), Some(later)],
        }));
        let static_surface = Rc::new(RefCell::new(Probe::default()));
        let mut ui = TreeTester::new(View {
            animated: animated.clone(),
            static_surface: static_surface.clone(),
            declarations: 0,
        });
        let declarations = ui.view().declarations;
        assert_eq!(ui.source.animation_deadline(), Some(due));
        assert_eq!(ui.source.animation_deadline(), Some(due));
        ui.frame();
        assert_eq!(ui.source.animation_deadline(), Some(later));
        ui.frame();
        assert_eq!(animated.borrow().paints, 2);
        assert_eq!(static_surface.borrow().paints, 1);
        assert_eq!(ui.view().declarations, declarations);
    }
}
