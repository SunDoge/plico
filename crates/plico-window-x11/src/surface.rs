//! An XCB connection and XID must outlive every swapchain referencing them.
use super::*;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle, XcbDisplayHandle,
    XcbWindowHandle,
};
use std::{num::NonZeroU32, ptr::NonNull, sync::Mutex};
pub struct Surface {
    pub conn: Arc<XCBConnection>,
    pub screen: i32,
    pub id: NonZeroU32,
    pub visual: NonZeroU32,
    pub colormap: Option<u32>,
    pub extent: Mutex<[u32; 2]>,
    pub scale: f64,
}
impl Drop for Surface {
    fn drop(&mut self) {
        let _ = self.conn.destroy_window(self.id.get());
        if let Some(c) = self.colormap {
            let _ = self.conn.free_colormap(c);
        }
        let _ = self.conn.flush();
    }
}
impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let ptr =
            NonNull::new(self.conn.get_raw_xcb_connection()).ok_or(HandleError::Unavailable)?;
        // SAFETY: self holds the live XCB connection for the entire borrow.
        Ok(unsafe {
            DisplayHandle::borrow_raw(XcbDisplayHandle::new(Some(ptr), self.screen).into())
        })
    }
}
impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let mut handle = XcbWindowHandle::new(self.id);
        handle.visual_id = Some(self.visual);
        // SAFETY: owned XID is released in Surface::drop, after the borrow ends.
        Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
    }
}
impl plico_wgpu::SurfaceHost for Surface {
    fn surface_size(&self) -> dpi::PhysicalSize<u32> {
        (*self.extent.lock().unwrap()).into()
    }
    fn scale_factor(&self) -> f64 {
        self.scale
    }
    fn show(&self) {
        let _ = self.conn.map_window(self.id.get());
        let _ = self.conn.flush();
    }
    fn pre_present_notify(&self) {}
}
impl Surface {
    pub fn pixels(&self, v: u32) -> u32 {
        (f64::from(v) * self.scale).round().clamp(1., 65535.) as u32
    }
}
