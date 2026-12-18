use super::*;
use wayland_protocols::xdg::dialog::v1::client::{
    xdg_dialog_v1::XdgDialogV1, xdg_wm_dialog_v1::XdgWmDialogV1,
};

wayland_client::delegate_noop!(State: ignore XdgWmDialogV1);
wayland_client::delegate_noop!(State: ignore XdgDialogV1);

pub(super) struct Hint(XdgDialogV1);

impl Hint {
    pub(super) fn bind(
        globals: &wayland_client::globals::GlobalList,
        child: &sctk::shell::xdg::window::Window,
        queue: &wayland_client::QueueHandle<State>,
    ) -> Option<Self> {
        let manager = globals.bind::<XdgWmDialogV1, _, _>(queue, 1..=1, ()).ok()?;
        let dialog = manager.get_xdg_dialog(child.xdg_toplevel(), queue, ());
        dialog.set_modal();
        manager.destroy();
        Some(Self(dialog))
    }
}

impl Drop for Hint {
    fn drop(&mut self) {
        self.0.destroy();
    }
}
