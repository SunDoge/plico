use super::{Key, State, Toplevel, WaylandLoop};
use std::time::Instant;
use wayland_client::{Connection, Dispatch, QueueHandle, protocol::wl_surface::WlSurface};
use wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1::{self, XdgActivationTokenV1 as Token},
    xdg_activation_v1::XdgActivationV1,
};

pub(super) type Manager = XdgActivationV1;
wayland_client::delegate_noop!(State: Manager);

#[derive(Default)]
pub(super) struct Pending {
    request: Option<(Token, Priority)>,
    token: Option<(String, Priority)>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Priority {
    Attention,
    Show,
    UserInput(Instant),
    Explicit,
}

impl Pending {
    fn clear_request(&mut self) {
        if let Some((request, _)) = self.request.take() {
            request.destroy();
        }
    }

    fn has_priority(&self, priority: Priority) -> bool {
        self.request
            .as_ref()
            .is_some_and(|(_, active)| *active >= priority)
            || self
                .token
                .as_ref()
                .is_some_and(|(_, active)| *active >= priority)
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.clear_request();
    }
}

pub(super) fn valid(token: &str) -> bool {
    !token.is_empty() && token.len() <= 4096 && !token.contains('\0')
}

impl Toplevel {
    fn activate(&mut self, manager: &Manager, token: String, priority: Priority) {
        if self.mapped {
            manager.activate(token, self.surface.role.wl_surface());
        } else {
            // A compositor can reject activation before the first buffer arrives.
            self.activation.token = Some((token, priority));
        }
    }

    pub fn activate_after_map(&mut self, manager: Option<&Manager>) {
        if let Some(manager) = manager
            && let Some((token, priority)) = self.activation.token.take()
        {
            self.activate(manager, token, priority);
        }
    }
}

impl Dispatch<Token, WlSurface> for State {
    fn event(
        state: &mut Self,
        request: &Token,
        event: xdg_activation_token_v1::Event,
        target: &WlSurface,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let xdg_activation_token_v1::Event::Done { token } = event else {
            return;
        };
        if let Some(key) = state.owner(target)
            && let Some(window) = state.windows.get_mut(&key)
            && let Some((pending, priority)) = &window.activation.request
            && pending == request
        {
            let priority = *priority;
            window.activation.clear_request();
            if let Some(manager) = &state.activation
                && valid(&token)
            {
                window.activate(manager, token, priority);
            }
        }
    }
}

impl WaylandLoop {
    pub(super) fn apply_activation_token(&mut self, key: Key, token: &str) -> bool {
        let (Some(manager), Some(window)) =
            (&self.state.activation, self.state.windows.get_mut(&key))
        else {
            return false;
        };
        if window.surface.role.window().is_none() || !valid(token) {
            return false;
        }
        window.activation.clear_request();
        window.activate(manager, token.to_owned(), Priority::Explicit);
        true
    }

    pub(super) fn request_activation(&mut self, key: Key, attention: bool) {
        let Some(manager) = &self.state.activation else {
            return;
        };
        let grab = if attention {
            None
        } else {
            self.state
                .devices
                .iter()
                .filter_map(|d| d.input.recent())
                .max_by_key(|g| g.at)
        };
        let source = grab
            .and_then(|g| self.state.windows.get(&g.key))
            .map(|w| w.surface.role.wl_surface().clone());
        let priority = if attention {
            Priority::Attention
        } else if let Some(grab) = grab {
            Priority::UserInput(grab.at)
        } else {
            Priority::Show
        };
        let Some(window) = self.state.windows.get_mut(&key) else {
            return;
        };
        if window.surface.role.window().is_none()
            || attention && !window.focused_seats.is_empty()
            || window.activation.has_priority(priority)
        {
            return;
        }
        // A newer input can supersede a pending request, even if the older
        // request also had an input serial. Ignore the superseded token.
        window.activation.clear_request();
        window.activation.token = None;
        let target = window.surface.role.wl_surface();
        let request = manager.get_activation_token(&self.qh, target.clone());
        if let Some(grab) = grab {
            request.set_serial(grab.serial, &grab.seat);
        }
        if let Some(surface) = &source {
            request.set_surface(surface);
        } else if attention {
            request.set_surface(target);
        }
        if !attention && let Some(id) = super::driver::app_id(&window.options) {
            request.set_app_id(id);
        }
        request.commit();
        window.activation.request = Some((request, priority));
    }
}
