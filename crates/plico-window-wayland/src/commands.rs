use super::{Key, State, Toplevel};
use plico_renderer::WindowCommand;
use smithay_client_toolkit::reexports::csd_frame::DecorationsFrame;
use smithay_client_toolkit::shell::xdg::window::DecorationMode;
use wayland_client::{Connection, Dispatch, QueueHandle, protocol::wl_callback::WlCallback};

#[derive(Clone, Copy)]
enum Mode {
    Maximized,
    Fullscreen,
}

#[derive(Default)]
pub(super) struct ModeRequests {
    maximized: Option<(bool, WlCallback)>,
    fullscreen: Option<(bool, WlCallback)>,
}

impl ModeRequests {
    fn slot(&mut self, mode: Mode) -> &mut Option<(bool, WlCallback)> {
        match mode {
            Mode::Maximized => &mut self.maximized,
            Mode::Fullscreen => &mut self.fullscreen,
        }
    }

    fn pending(&self, mode: Mode) -> Option<bool> {
        match mode {
            Mode::Maximized => self.maximized.as_ref(),
            Mode::Fullscreen => self.fullscreen.as_ref(),
        }
        .map(|(enabled, _)| *enabled)
    }
}

struct ModeSync(Key, Mode);

impl Dispatch<WlCallback, ModeSync> for State {
    fn event(
        state: &mut Self,
        callback: &WlCallback,
        _: wayland_client::protocol::wl_callback::Event,
        ModeSync(key, mode): &ModeSync,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(window) = state.windows.get_mut(key) {
            window
                .mode_requests
                .slot(*mode)
                .take_if(|(_, current)| current == callback);
        }
    }
}

impl Toplevel {
    pub(super) fn command(&mut self, command: WindowCommand, qh: &QueueHandle<State>) {
        use WindowCommand::*;
        let Some(window) = self.surface.role.window() else {
            match command {
                Close => self.close = true,
                SetWindowLevel(level) => self.set_layer_level(level),
                _ => {}
            }
            return;
        };
        match command {
            Close => self.close = true,
            Minimize => window.set_minimized(),
            SetMaximized(value) => self.request_mode(Mode::Maximized, Some(value), qh),
            ToggleMaximized => self.request_mode(Mode::Maximized, None, qh),
            SetFullscreen(value) => self.request_mode(Mode::Fullscreen, Some(value), qh),
            ToggleFullscreen => self.request_mode(Mode::Fullscreen, None, qh),
            SetTitle(_) | RestoreTitle => {
                self.title = match command {
                    SetTitle(mut title) => {
                        title.retain(|c| c != '\0');
                        Some(title)
                    }
                    _ => None,
                };
                let title = self.title.as_ref().unwrap_or(&self.options.title);
                if let Some(frame) = &mut self.frame {
                    frame.set_title(title.clone());
                }
                window.set_title(title.clone());
            }
            SetTitlebarOverlay(_) => {}
            SetDecorations(enabled) if enabled == self.options.decorations => {}
            SetDecorations(enabled) => {
                self.frame = None;
                self.options.decorations = enabled;
                window.request_decoration_mode(Some(
                    if super::decor::prefer_server_decorations(&self.options) {
                        DecorationMode::Server
                    } else {
                        DecorationMode::Client
                    },
                ));
            }
            // xdg-shell has no arbitrary stacking, unminimize or attention request.
            SetWindowLevel(_) => {}
            StartDragging | Show | RequestAttention => unreachable!("handled by WaylandLoop"),
        }
    }

    fn request_mode(&mut self, mode: Mode, explicit: Option<bool>, qh: &QueueHandle<State>) {
        let Some(window) = self.surface.role.window() else {
            return;
        };
        let enabled = explicit.unwrap_or_else(|| !self.effective_mode(mode));
        match (mode, enabled) {
            (Mode::Maximized, true) => window.set_maximized(),
            (Mode::Maximized, false) => window.unset_maximized(),
            (Mode::Fullscreen, true) => window.set_fullscreen(None),
            (Mode::Fullscreen, false) => window.unset_fullscreen(),
        }
        // Until the compositor has processed this request, another toggle
        // must invert the outstanding intent. Afterwards use configure state,
        // including when the compositor denied the requested change.
        let sync = self
            .surface
            .connection()
            .display()
            .sync(qh, ModeSync(self.metrics.window_key, mode));
        *self.mode_requests.slot(mode) = Some((enabled, sync));
    }

    fn effective_mode(&self, mode: Mode) -> bool {
        self.mode_requests
            .pending(mode)
            .unwrap_or(match (self.configured, mode) {
                (true, Mode::Maximized) => self.metrics.maximized,
                (true, Mode::Fullscreen) => self.metrics.fullscreen,
                (false, Mode::Maximized) => self.options.maximized,
                (false, Mode::Fullscreen) => self.options.fullscreen,
            })
    }

    pub(super) fn window_mode(&self) -> plico_window::WindowMode {
        plico_window::WindowMode {
            maximized: self.effective_mode(Mode::Maximized),
            fullscreen: self.effective_mode(Mode::Fullscreen),
        }
    }
}
