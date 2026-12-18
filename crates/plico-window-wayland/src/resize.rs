//! Transparent grip strips for frameless windows without an Adwaita shadow.
//! Keep hit targets outside the content, including at fractional display scales.
use super::*;
use plico_renderer::WindowResizeEdges as Sides;
use sctk::{seat::pointer::CursorIcon, shm::slot::SlotPool, subcompositor::SubcompositorState};
use wayland_client::{
    QueueHandle,
    protocol::{wl_shm::Format, wl_subsurface::WlSubsurface},
};
use wayland_protocols::{
    wp::viewporter::client::wp_viewport::WpViewport,
    xdg::shell::client::xdg_toplevel::ResizeEdge as Edge,
};

const MARGIN: i32 = 8;
pub(super) struct Grip {
    surface: WlSurface,
    sub: WlSubsurface,
    viewport: Option<WpViewport>,
    side: Sides,
    rect: [i32; 4],
}
impl Drop for Grip {
    fn drop(&mut self) {
        if let Some(viewport) = &self.viewport {
            viewport.destroy();
        }
        self.sub.destroy();
        self.surface.destroy();
    }
}

fn transparent(surface: &WlSurface, shm: &sctk::shm::Shm, w: i32, h: i32) -> Option<()> {
    let mut pool = SlotPool::new((w * h * 4) as usize, shm).ok()?;
    let (buffer, pixels) = pool.create_buffer(w, h, w * 4, Format::Argb8888).ok()?;
    pixels.fill(0);
    buffer.attach_to(surface).ok()?;
    surface.damage(0, 0, w, h);
    Some(())
}

impl Toplevel {
    pub(super) fn configure_grips(
        &mut self,
        qh: &QueueHandle<State>,
        shm: &sctk::shm::Shm,
        sub: Option<&SubcompositorState>,
    ) {
        let allowed = self.options.effective_resize_edges() - self.metrics.tiled_edges;
        if self.options.decorations
            || self.frame.is_some()
            || self.metrics.maximized
            || self.metrics.fullscreen
            || self.options.input_mode == plico_renderer::WindowInputMode::Passthrough
            || allowed.is_empty()
        {
            self.grips.clear();
            return;
        }
        self.grips.retain(|grip| allowed.contains(grip.side));
        let Some(sub) = sub else { return };
        for side in [Sides::LEFT, Sides::RIGHT, Sides::TOP, Sides::BOTTOM] {
            if !allowed.contains(side) {
                continue;
            }
            let index = self.grips.iter().position(|g| g.side == side);
            let grip = match index {
                Some(i) => &mut self.grips[i],
                None => {
                    let (sub, surface) =
                        sub.create_subsurface(self.surface.role.wl_surface().clone(), qh);
                    let viewport = self.surface.child_viewport(&surface);
                    self.grips.push(Grip {
                        sub,
                        surface,
                        viewport,
                        side,
                        rect: [0; 4],
                    });
                    self.grips.last_mut().unwrap()
                }
            };
            let rect = grip_rect(
                side,
                allowed,
                self.metrics.logical_width,
                self.metrics.logical_height,
            );
            if rect == grip.rect {
                continue;
            }
            let [x, y, w, h] = rect;
            if let Some(vp) = &grip.viewport {
                if grip.rect[2] == 0 && transparent(&grip.surface, shm, 1, 1).is_none() {
                    continue;
                }
                vp.set_destination(w, h);
            } else if transparent(&grip.surface, shm, w, h).is_none() {
                continue;
            }
            grip.sub.set_position(x, y);
            grip.surface.commit();
            grip.rect = rect;
        }
    }

    pub(super) fn grip_edge(&self, s: &WlSurface, pos: (f64, f64)) -> Option<Edge> {
        let grip = self.grips.iter().find(|g| g.surface == *s)?;
        let (x, y) = (
            pos.0 + f64::from(grip.rect[0]),
            pos.1 + f64::from(grip.rect[1]),
        );
        let (w, h) = (
            f64::from(self.metrics.logical_width),
            f64::from(self.metrics.logical_height),
        );
        let corner = f64::from(MARGIN).min(w * 0.5).min(h * 0.5);
        let allowed = self.options.effective_resize_edges() - self.metrics.tiled_edges;
        let left = allowed.contains(Sides::LEFT) && x < corner;
        let right = allowed.contains(Sides::RIGHT) && x >= w - corner;
        let top = allowed.contains(Sides::TOP) && y < corner;
        let bottom = allowed.contains(Sides::BOTTOM) && y >= h - corner;
        match (left, right, top, bottom) {
            (true, _, true, _) => Some(Edge::TopLeft),
            (_, true, true, _) => Some(Edge::TopRight),
            (true, _, _, true) => Some(Edge::BottomLeft),
            (_, true, _, true) => Some(Edge::BottomRight),
            (true, _, _, _) => Some(Edge::Left),
            (_, true, _, _) => Some(Edge::Right),
            (_, _, true, _) => Some(Edge::Top),
            (_, _, _, true) => Some(Edge::Bottom),
            _ => None,
        }
    }
}

fn grip_rect(side: Sides, allowed: Sides, width: u32, height: u32) -> [i32; 4] {
    let (w, h) = (width.min(0x7fffff) as i32, height.min(0x7fffff) as i32);
    let left = i32::from(allowed.contains(Sides::LEFT)) * MARGIN;
    let right = i32::from(allowed.contains(Sides::RIGHT)) * MARGIN;
    match side {
        Sides::LEFT => [-MARGIN, 0, MARGIN, h],
        Sides::RIGHT => [w, 0, MARGIN, h],
        Sides::TOP => [-left, -MARGIN, w + left + right, MARGIN],
        _ => [-left, h, w + left + right, MARGIN],
    }
}
pub(super) fn cursor(edge: Edge) -> CursorIcon {
    match edge {
        Edge::Top => CursorIcon::NResize,
        Edge::TopRight => CursorIcon::NeResize,
        Edge::Right => CursorIcon::EResize,
        Edge::BottomRight => CursorIcon::SeResize,
        Edge::Bottom => CursorIcon::SResize,
        Edge::BottomLeft => CursorIcon::SwResize,
        Edge::Left => CursorIcon::WResize,
        Edge::TopLeft => CursorIcon::NwResize,
        _ => CursorIcon::Default,
    }
}
