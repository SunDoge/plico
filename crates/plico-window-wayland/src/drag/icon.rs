//! Keep the drag icon's role alive until the compositor finishes the transfer.
use super::*;
pub(super) struct Icon(pub WlSurface);
impl Drop for Icon {
    fn drop(&mut self) {
        self.0.destroy();
    }
}
impl Icon {
    pub fn new(
        qh: &Queue,
        compositor: &CompositorState,
        shm: &sctk::shm::Shm,
        image: plico_window::DragPixels,
    ) -> Option<Self> {
        let [w, h] = image.size;
        let b = crate::icon::rgba_buffer(shm, w, h, &image.bytes)?;
        let icon = Self(compositor.create_surface(qh));
        let [x, y] = image.offset;
        if icon.0.version() >= 5 {
            icon.0.offset(x, y);
            b.attach_to(&icon.0).ok()?;
        } else {
            b.activate().ok()?;
            icon.0.attach(Some(b.wl_buffer()), x, y);
        }
        icon.0.damage(0, 0, w as i32, h as i32);
        Some(icon)
    }
}
