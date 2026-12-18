//! Adapted from winit-wayland 0.31.0-beta.4 (Apache-2.0), revision
//! d597ced770f3263f66ab901cc27bf7984e314465, src/types/xdg_toplevel_icon_manager.rs
//! and src/window/state.rs. Plico changes: support named icons and use the
//! same native-endian pixel conversion as drag previews. See licenses/Winit-Apache-2.0.txt.
use super::*;
use plico_renderer::WindowIcon;
use sctk::shm::slot::{Buffer, SlotPool};
use wayland_client::{QueueHandle, protocol::wl_shm::Format};
pub(super) use wayland_protocols::xdg::toplevel_icon::v1::client::{
    xdg_toplevel_icon_manager_v1::XdgToplevelIconManagerV1 as Manager,
    xdg_toplevel_icon_v1::XdgToplevelIconV1 as Icon,
};
wayland_client::delegate_noop!(State: ignore Manager);
wayland_client::delegate_noop!(State: ignore Icon);

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 255 && !name.contains(['/', '\0'])
}

pub(super) fn apply(
    manager: &Manager,
    window: &sctk::shell::xdg::window::Window,
    icon: &WindowIcon,
    shm: &sctk::shm::Shm,
    qh: &QueueHandle<State>,
) {
    // The compositor may read the buffer until the icon is destroyed.
    let buffer = icon
        .rgba()
        .and_then(|(side, pixels)| rgba_buffer(shm, side, side, pixels));
    let name = match icon {
        WindowIcon::Named(name) if valid_name(name) => Some(name),
        _ => None,
    };
    if name.is_none() && buffer.is_none() {
        return;
    }
    let handle = manager.create_icon(qh, ());
    if let Some(name) = name {
        handle.set_name(name.clone());
    }
    if let Some(b) = &buffer {
        handle.add_buffer(b.wl_buffer(), 1);
    }
    manager.set_icon(window.xdg_toplevel(), Some(&handle));
    handle.destroy();
}

pub(super) fn rgba_buffer(shm: &sctk::shm::Shm, w: u32, h: u32, bytes: &[u8]) -> Option<Buffer> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 || bytes.len() != (w * h * 4) as usize {
        return None;
    }
    let mut pool = SlotPool::new(bytes.len(), shm).ok()?;
    let (b, pixels) = pool
        .create_buffer(w as i32, h as i32, w as i32 * 4, Format::Argb8888)
        .ok()?;
    for (rgba, out) in bytes
        .as_chunks::<4>()
        .0
        .iter()
        .zip(pixels.as_chunks_mut::<4>().0)
    {
        let a = u32::from(rgba[3]);
        let channel = |i: usize| (u32::from(rgba[i]) * a + 127) / 255;
        let argb = a << 24 | channel(0) << 16 | channel(1) << 8 | channel(2);
        out.copy_from_slice(&argb.to_ne_bytes());
    }
    Some(b)
}
