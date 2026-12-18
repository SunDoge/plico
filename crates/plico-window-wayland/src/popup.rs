use super::*;
use sctk::shell::xdg::{
    XdgPositioner, XdgSurface,
    popup::{Popup, PopupConfigure, PopupHandler},
};
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::xdg::shell::client::xdg_positioner::{
    Anchor, ConstraintAdjustment as Adjust, Gravity,
};

impl WaylandLoop {
    /// Position in parent content coordinates. Only grab with an input serial
    /// issued for this owner, before committing the new xdg_popup.
    pub(super) fn open_popup(
        &mut self,
        key: Key,
        owner: Key,
        options: WindowOptions,
        anchor: [i32; 2],
        rtl: bool,
    ) -> Result<Option<u32>, Whatever> {
        if self.state.windows.contains_key(&key) {
            snafu::whatever!("Window key already mounted");
        }
        let Some(parent) = self.state.windows.get(&owner) else {
            snafu::whatever!("No parent for popup")
        };
        let Some(window) = parent.surface.role.window() else {
            snafu::whatever!("Popup owner must be a toplevel")
        };
        let pos = XdgPositioner::new(&self.shell).whatever_context("Create popup positioner")?;
        let options = options.normalized();
        let (width, height) = options.initial_inner_size;
        pos.set_size(
            width.min(i32::MAX as u32) as i32,
            height.min(i32::MAX as u32) as i32,
        );
        if pos.version() >= 3 {
            pos.set_reactive();
        }
        let [x, y] = bounded_anchor(anchor, parent.window_geometry());
        pos.set_anchor_rect(x, y, 1, 1);
        pos.set_anchor(Anchor::TopLeft);
        pos.set_gravity(if rtl {
            Gravity::BottomLeft
        } else {
            Gravity::BottomRight
        });
        pos.set_constraint_adjustment(
            Adjust::FlipX
                | Adjust::FlipY
                | Adjust::SlideX
                | Adjust::SlideY
                | Adjust::ResizeX
                | Adjust::ResizeY,
        );
        let surface = self.state.compositor.create_surface(&self.qh);
        let popup = Popup::from_surface(
            Some(window.xdg_surface()),
            &pos,
            &self.qh,
            surface,
            &self.shell,
        )
        .whatever_context("Create popup")?;
        let grab_seat = self
            .state
            .devices
            .iter_mut()
            .filter(|d| d.input.recent().is_some_and(|g| g.key == owner))
            .max_by_key(|d| d.input.recent().map(|g| g.at))
            .and_then(|d| {
                let grab = d.input.popup_grab(owner)?;
                popup.xdg_popup().grab(&grab.seat, grab.serial);
                Some(d.id)
            });
        let surface = Surface::new(
            self.conn.clone(),
            surface::Role::Popup(popup),
            self.state.compositor.clone(),
            &self.globals,
            &self.qh,
        );
        self.mount(key, Arc::new(surface), options, None);
        Ok(grab_seat)
    }
}

// The protocol uses the parent's window geometry (including CSD) and
// requires the entire 1×1 anchor rectangle to fit inside it.
fn bounded_anchor([x, y]: [i32; 2], [left, top, width, height]: [i32; 4]) -> [i32; 2] {
    [
        x.saturating_sub(left).clamp(0, width - 1),
        y.saturating_sub(top).clamp(0, height - 1),
    ]
}

#[test]
fn anchor_is_converted_from_content_once_and_clamped_to_parent_geometry() {
    let decorated = [-4, -32, 328, 240];
    assert_eq!(bounded_anchor([0, 0], decorated), [4, 32]);
    assert_eq!(bounded_anchor([i32::MAX, i32::MIN], decorated), [327, 0]);
    assert_eq!(bounded_anchor([1, 1], [0, 0, 1, 1]), [0, 0]);
}
impl PopupHandler for State {
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        popup: &Popup,
        c: PopupConfigure,
    ) {
        if let Some(w) = self.window(popup.wl_surface()) {
            w.metrics.logical_width = c.width.max(1) as u32;
            w.metrics.logical_height = c.height.max(1) as u32;
            w.configured = true;
            w.dirty = true;
        }
    }
    fn done(&mut self, _: &Connection, _: &QueueHandle<Self>, popup: &Popup) {
        if let Some(w) = self.window(popup.wl_surface()) {
            w.close = true;
        }
    }
}
