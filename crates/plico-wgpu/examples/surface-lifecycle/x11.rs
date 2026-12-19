//! A real XCB drawable for swapchain tests. Query geometry synchronously so
//! lifecycle probes do not depend on a desktop event loop or a window manager.
use super::SurfaceHost;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle, XcbDisplayHandle,
    XcbWindowHandle,
};
use std::{num::NonZeroU32, ptr::NonNull, sync::Arc};
use x11rb::{connection::Connection, protocol::xproto::*, xcb_ffi::XCBConnection};
pub struct Drawable {
    pub(super) conn: XCBConnection,
    screen: usize,
    pub(super) id: NonZeroU32,
}
impl Drawable {
    pub fn open(width: u16, height: u16) -> Arc<Self> {
        let (conn, screen) = XCBConnection::connect(None).unwrap();
        let root = &conn.setup().roots[screen];
        let id = conn.generate_id().unwrap();
        conn.create_window(
            root.root_depth,
            id,
            root.root,
            0,
            0,
            width,
            height,
            0,
            WindowClass::INPUT_OUTPUT,
            root.root_visual,
            &CreateWindowAux::new(),
        )
        .unwrap()
        .check()
        .unwrap();
        Arc::new(Self {
            conn,
            screen,
            id: NonZeroU32::new(id).unwrap(),
        })
    }
    pub fn resize(&self, [width, height]: [u32; 2]) {
        self.conn
            .configure_window(
                self.id.get(),
                &ConfigureWindowAux::new().width(width).height(height),
            )
            .unwrap()
            .check()
            .unwrap();
    }
    pub fn hide(&self) {
        self.conn
            .unmap_window(self.id.get())
            .unwrap()
            .check()
            .unwrap();
    }
}
impl HasDisplayHandle for Drawable {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let ptr =
            NonNull::new(self.conn.get_raw_xcb_connection()).ok_or(HandleError::Unavailable)?;
        // SAFETY: the drawable owns the connection for the entire borrow.
        Ok(unsafe {
            DisplayHandle::borrow_raw(XcbDisplayHandle::new(Some(ptr), self.screen as i32).into())
        })
    }
}
impl HasWindowHandle for Drawable {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the server destroys the XID on connection close.
        Ok(unsafe { WindowHandle::borrow_raw(XcbWindowHandle::new(self.id).into()) })
    }
}
impl SurfaceHost for Drawable {
    fn surface_size(&self) -> dpi::PhysicalSize<u32> {
        let geom = self
            .conn
            .get_geometry(self.id.get())
            .unwrap()
            .reply()
            .unwrap();
        dpi::PhysicalSize::new(geom.width.into(), geom.height.into())
    }
    fn scale_factor(&self) -> f64 {
        1.
    }
    fn show(&self) {
        self.conn
            .map_window(self.id.get())
            .unwrap()
            .check()
            .unwrap();
    }
    fn pre_present_notify(&self) {}
}
