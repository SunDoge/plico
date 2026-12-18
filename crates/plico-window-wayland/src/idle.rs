use super::{State, Toplevel};
use wayland_client::QueueHandle;
pub(super) use wayland_protocols::wp::idle_inhibit::zv1::client::zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1 as Manager;
use wayland_protocols::wp::idle_inhibit::zv1::client::zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1;

wayland_client::delegate_noop!(State: ignore Manager);
wayland_client::delegate_noop!(State: ignore ZwpIdleInhibitorV1);

pub(super) struct Inhibitor(ZwpIdleInhibitorV1);

impl Drop for Inhibitor {
    fn drop(&mut self) {
        self.0.destroy();
    }
}

impl Toplevel {
    pub(super) fn sync_idle_inhibit(
        &mut self,
        requested: bool,
        manager: Option<&Manager>,
        queue: &QueueHandle<State>,
    ) {
        if !requested || !self.mapped || self.metrics.occluded {
            self.idle_inhibitor = None;
        } else if self.idle_inhibitor.is_none()
            && let Some(manager) = manager
        {
            self.idle_inhibitor = Some(Inhibitor(manager.create_inhibitor(
                self.surface.role.wl_surface(),
                queue,
                (),
            )));
        }
    }
}
