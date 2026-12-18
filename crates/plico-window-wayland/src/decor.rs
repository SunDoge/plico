//! Let the compositor decorate where possible. Otherwise draw a title bar and
//! resize handles on subsurfaces, outside the Tree's logical coordinate space.
use super::{State, WindowOptions};
use plico_renderer::WindowInputMode;
use sctk_adwaita::{AdwaitaFrame, FrameConfig};
use smithay_client_toolkit::{
    reexports::csd_frame::{DecorationsFrame, FrameAction, FrameClick, ResizeEdge, WindowState},
    seat::pointer::{BTN_LEFT, BTN_RIGHT, CursorIcon, PointerEvent, PointerEventKind},
    shell::xdg::{
        XdgSurface,
        window::{DecorationMode, Window, WindowConfigure},
    },
    shm::Shm,
};
use std::{num::NonZeroU32, time::Duration};
use wayland_client::{
    Proxy, QueueHandle,
    protocol::{wl_seat::WlSeat, wl_surface::WlSurface},
};
use wayland_protocols::xdg::shell::client::xdg_toplevel::ResizeEdge as Edge;

pub(super) fn is_floating(c: &WindowConfigure) -> bool {
    !c.state
        .intersects(WindowState::FULLSCREEN | WindowState::MAXIMIZED | WindowState::TILED)
}

pub(super) fn prefer_server_decorations(options: &WindowOptions) -> bool {
    options.decorations && options.input_mode != WindowInputMode::Passthrough
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct SizeHints {
    min: Option<(u32, u32)>,
    max: Option<(u32, u32)>,
}

impl SizeHints {
    pub fn new(options: &WindowOptions, floating_size: (u32, u32), borders: (u32, u32)) -> Self {
        let outer = |(w, h): (u32, u32)| {
            (
                w.saturating_add(borders.0).min(i32::MAX as u32),
                h.saturating_add(borders.1).min(i32::MAX as u32),
            )
        };
        if options.resizable {
            Self {
                min: options.min_inner_size.map(outer),
                max: options.max_inner_size.map(outer),
            }
        } else {
            let size = Some(outer(floating_size));
            Self {
                min: size,
                max: size,
            }
        }
    }

    pub fn apply(self, window: &Window) {
        window.set_min_size(self.min);
        window.set_max_size(self.max);
    }
}

/// A title-bar button may only activate when the contact began on it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct DecorationPress(std::mem::Discriminant<FrameAction>);

impl DecorationPress {
    fn hit(frame: &mut AdwaitaFrame<State>, at: Duration) -> Option<(Self, FrameAction)> {
        let action = frame.on_click(at, FrameClick::Normal, false)?;
        matches!(
            action,
            FrameAction::Close
                | FrameAction::Minimize
                | FrameAction::Maximize
                | FrameAction::UnMaximize
        )
        .then(|| (Self(std::mem::discriminant(&action)), action))
    }
}

#[derive(Clone, Copy)]
pub(super) enum DirectClick {
    Down,
    Up(DecorationPress),
}

impl super::Toplevel {
    pub fn configure_decorations(
        &mut self,
        qh: &QueueHandle<State>,
        c: &WindowConfigure,
        shm: &crate::sctk::shm::Shm,
        compositor: &std::sync::Arc<crate::CompositorState>,
        sub: Option<&std::sync::Arc<crate::sctk::subcompositor::SubcompositorState>>,
    ) {
        let Some(window) = self.surface.role.window() else {
            return;
        };
        let framed = c.decoration_mode == DecorationMode::Client
            // Adwaita's decoration subsurfaces have their own pointer input regions.
            && self.options.input_mode != WindowInputMode::Passthrough
            && (self.options.decorations
                || (self.options.linux_csd
                    && self.options.has_shadow
                    && !c.state.intersects(WindowState::TILED)));
        if !framed {
            self.frame = None;
        } else if self.frame.is_none()
            && let Some(sub) = sub
        {
            let mut config = FrameConfig::auto();
            config.hide_titlebar = !self.options.decorations;
            config.hide_border = !self.options.decorations;
            match AdwaitaFrame::new(
                window,
                shm,
                compositor.clone(),
                sub.clone(),
                qh.clone(),
                config,
            ) {
                Ok(mut frame) => {
                    self.frame_scale = 0.;
                    frame.set_title(self.title.as_ref().unwrap_or(&self.options.title).clone());
                    frame.set_resizable(self.options.resizable);
                    self.frame = Some(frame);
                }
                Err(e) => eprintln!("Wayland decorations unavailable: {e}"),
            }
        }
        let borders = if let Some(frame) = &mut self.frame {
            frame.update_state(c.state);
            frame.update_wm_capabilities(c.capabilities);
            frame.add_borders(0, 0)
        } else {
            (0, 0)
        };
        // A zero axis lets the client choose. Restore the floating client
        // extent when leaving compositor-managed geometry.
        let size = if !is_floating(c) {
            let current = (self.metrics.logical_width, self.metrics.logical_height);
            let (width, _) = configure_axis(c.new_size.0, borders.0, current.0, 0, 1..=u32::MAX);
            let (height, _) = configure_axis(c.new_size.1, borders.1, current.1, 0, 1..=u32::MAX);
            (width, height)
        } else if !self.options.resizable {
            self.floating_size
        } else {
            let min = self.options.min_inner_size.unwrap_or((1, 1));
            let max = self.options.max_inner_size.unwrap_or((u32::MAX, u32::MAX));
            let bounds = c.suggested_bounds.unwrap_or_default();
            let (width, preferred_width) = configure_axis(
                c.new_size.0,
                borders.0,
                self.floating_size.0,
                bounds.0,
                min.0..=max.0,
            );
            let (height, preferred_height) = configure_axis(
                c.new_size.1,
                borders.1,
                self.floating_size.1,
                bounds.1,
                min.1..=max.1,
            );
            self.floating_size = (preferred_width, preferred_height);
            (width, height)
        };
        (self.metrics.logical_width, self.metrics.logical_height) = size;
        self.configure_grips(qh, shm, sub.map(AsRef::as_ref));
        self.update_geometry();
    }
    pub fn update_geometry(&mut self) {
        let Some(window) = self.surface.role.window() else {
            return;
        };
        let (w, h) = (self.metrics.logical_width, self.metrics.logical_height);
        let borders = self.frame.as_ref().map_or((0, 0), |f| f.add_borders(0, 0));
        let hints = SizeHints::new(&self.options, self.floating_size, borders);
        if hints != self.size_hints {
            hints.apply(window);
            self.size_hints = hints;
        }
        if let Some(frame) = &mut self.frame {
            frame.resize(NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap());
        }
        let [x, y, width, height] = self.window_geometry();
        window
            .xdg_surface()
            .set_window_geometry(x, y, width, height);
    }

    pub fn window_geometry(&self) -> [i32; 4] {
        let (w, h) = (self.metrics.logical_width, self.metrics.logical_height);
        let (x, y, width, height) = if let Some(frame) = &self.frame {
            let (x, y) = frame.location();
            let (width, height) = frame.add_borders(w, h);
            (x, y, width, height)
        } else {
            (0, 0, w, h)
        };
        [
            x,
            y,
            width.clamp(1, i32::MAX as u32) as i32,
            height.clamp(1, i32::MAX as u32) as i32,
        ]
    }

    pub fn draw_decorations(&mut self) {
        if let Some(frame) = &mut self.frame {
            if self.frame_scale != self.metrics.scale_factor {
                self.frame_scale = self.metrics.scale_factor;
                frame.set_scaling_factor(self.frame_scale);
            }
            if frame.is_dirty() && frame.draw() && !self.dirty {
                self.surface.role.wl_surface().commit();
            }
        }
    }

    pub fn decoration_pointer(
        &mut self,
        qh: &QueueHandle<State>,
        e: &PointerEvent,
        input: &mut super::input::Input,
        shm: &Shm,
    ) {
        use PointerEventKind::*;
        match e.kind {
            Enter { .. } | Motion { .. } => {
                let icon = self
                    .grip_edge(&e.surface, e.position)
                    .map(super::resize::cursor)
                    .or_else(|| {
                        self.frame.as_mut()?.click_point_moved(
                            Duration::ZERO,
                            &e.surface.id(),
                            e.position.0,
                            e.position.1,
                        )
                    });
                if let Some(icon) =
                    icon.or_else(|| matches!(e.kind, Enter { .. }).then_some(CursorIcon::Default))
                {
                    input.set_decoration_cursor(self.surface.connection(), icon, shm);
                }
            }
            Leave { .. } => {
                if let Some(frame) = &mut self.frame {
                    frame.click_point_left();
                }
            }
            Press {
                time,
                button,
                serial,
            }
            | Release {
                time,
                button,
                serial,
            } => {
                let pressed = matches!(e.kind, Press { .. });
                let previous_press = if button == BTN_LEFT {
                    input.decoration_press.take()
                } else {
                    None
                };
                if let Some(edge) = self.grip_edge(&e.surface, e.position) {
                    if pressed
                        && button == BTN_LEFT
                        && let Some(window) = self.surface.role.window()
                        && let Some(seat) = input.pointer_seat()
                    {
                        window.resize(seat, serial, edge);
                    }
                    return;
                }
                let action = if let Some(frame) = &mut self.frame {
                    let at = Duration::from_millis(time.into());
                    if frame
                        .click_point_moved(at, &e.surface.id(), e.position.0, e.position.1)
                        .is_none()
                    {
                        return;
                    }
                    match (button, pressed) {
                        (BTN_LEFT, true) => {
                            input.decoration_press = DecorationPress::hit(frame, at)
                                .map(|(hit, _)| (e.surface.clone(), hit));
                            frame.on_click(at, FrameClick::Normal, true)
                        }
                        (BTN_LEFT, false) => previous_press
                            .filter(|(surface, _)| *surface == e.surface)
                            .and_then(|(_, expected)| {
                                DecorationPress::hit(frame, at)
                                    .filter(|(hit, _)| *hit == expected)
                                    .map(|(_, action)| action)
                            }),
                        (BTN_RIGHT, _) => frame.on_click(at, FrameClick::Alternate, pressed),
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(action) = action
                    && let Some(seat) = input.pointer_seat()
                {
                    self.frame_action(qh, seat, serial, action, pressed);
                }
            }
            _ => {}
        }
    }

    // Direct input has no wl_pointer enter event. Resolve the decoration at the
    // contact position and leave no persistent mouse hover after a tap.
    pub fn decoration_contact(
        &mut self,
        qh: &QueueHandle<State>,
        surface: &WlSurface,
        position: (f64, f64),
        seat: &WlSeat,
        (serial, time): (u32, u32),
        click: DirectClick,
    ) -> Option<DecorationPress> {
        let pressed = matches!(click, DirectClick::Down);
        if let Some(edge) = self.grip_edge(surface, position) {
            if pressed && let Some(window) = self.surface.role.window() {
                window.resize(seat, serial, edge);
            }
            return None;
        }
        let frame = self.frame.as_mut()?;
        let at = Duration::from_millis(time.into());
        frame.click_point_moved(at, &surface.id(), position.0, position.1)?;
        // Adwaita reports buttons only on release, based on the current
        // location. Query that hit on down before applying the press action.
        let release = DecorationPress::hit(frame, at);
        let action = match click {
            DirectClick::Down => frame.on_click(at, FrameClick::Normal, true),
            DirectClick::Up(start) => release
                .filter(|(hit, _)| *hit == start)
                .map(|(_, action)| action),
        };
        frame.click_point_left();
        if let Some(action) = action {
            self.frame_action(qh, seat, serial, action, pressed);
        }
        pressed.then_some(release).flatten().map(|(hit, _)| hit)
    }

    fn frame_action(
        &mut self,
        qh: &QueueHandle<State>,
        seat: &WlSeat,
        serial: u32,
        action: FrameAction,
        pressed: bool,
    ) {
        let Some(window) = self.surface.role.window() else {
            return;
        };
        match action {
            FrameAction::Close => self.close = true,
            FrameAction::Minimize => window.set_minimized(),
            FrameAction::Maximize | FrameAction::UnMaximize => {
                self.command(plico_renderer::WindowCommand::ToggleMaximized, qh);
            }
            FrameAction::Move => window.move_(seat, serial),
            FrameAction::ShowMenu(x, y) => window.show_window_menu(seat, serial, (x, y)),
            FrameAction::Resize(edge) if pressed => {
                if let Some(edge) = permitted_edge(edge, self.options.effective_resize_edges()) {
                    window.resize(seat, serial, edge);
                }
            }
            _ => {}
        }
    }
}

fn configure_axis(
    requested: Option<NonZeroU32>,
    borders: u32,
    preferred: u32,
    bound: u32,
    limits: std::ops::RangeInclusive<u32>,
) -> (u32, u32) {
    if let Some(outer) = requested {
        let size = outer
            .get()
            .saturating_sub(borders)
            .clamp(*limits.start(), *limits.end());
        return (size, size);
    }
    // Bounds are advisory. Keep the preferred size so it can be restored
    // when more space becomes available.
    let size = if bound == 0 {
        preferred
    } else {
        preferred.min(bound.saturating_sub(borders).max(*limits.start()))
    };
    (size, preferred)
}

impl State {
    pub(super) fn decoration_owner(&self, s: &WlSurface) -> Option<super::Key> {
        self.owner(
            s.data::<crate::sctk::compositor::SurfaceData<()>>()?
                .parent_surface()?,
        )
    }
}

use plico_renderer::WindowResizeEdges as Sides;

// A fixed axis turns a corner drag into a single-edge resize.
fn permitted_edge(edge: ResizeEdge, allowed: Sides) -> Option<Edge> {
    let sides = match edge {
        ResizeEdge::Top => Sides::TOP,
        ResizeEdge::Bottom => Sides::BOTTOM,
        ResizeEdge::Left => Sides::LEFT,
        ResizeEdge::Right => Sides::RIGHT,
        ResizeEdge::TopLeft => Sides::TOP | Sides::LEFT,
        ResizeEdge::TopRight => Sides::TOP | Sides::RIGHT,
        ResizeEdge::BottomLeft => Sides::BOTTOM | Sides::LEFT,
        ResizeEdge::BottomRight => Sides::BOTTOM | Sides::RIGHT,
        _ => return None,
    } & allowed;
    match sides {
        Sides::TOP => Some(Edge::Top),
        Sides::BOTTOM => Some(Edge::Bottom),
        Sides::LEFT => Some(Edge::Left),
        Sides::RIGHT => Some(Edge::Right),
        _ if sides == Sides::TOP | Sides::LEFT => Some(Edge::TopLeft),
        _ if sides == Sides::TOP | Sides::RIGHT => Some(Edge::TopRight),
        _ if sides == Sides::BOTTOM | Sides::LEFT => Some(Edge::BottomLeft),
        _ if sides == Sides::BOTTOM | Sides::RIGHT => Some(Edge::BottomRight),
        _ => None,
    }
}

#[test]
fn resize_respects_allowed_axes() {
    assert_eq!(
        permitted_edge(ResizeEdge::TopRight, Sides::RIGHT),
        Some(Edge::Right)
    );
    assert_eq!(
        permitted_edge(ResizeEdge::TopRight, Sides::all()),
        Some(Edge::TopRight)
    );
    assert_eq!(permitted_edge(ResizeEdge::Top, Sides::RIGHT), None);
}
